// SPDX-License-Identifier: MPL-2.0
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};
use tokio::sync::oneshot;
use zoro_core::{
    State,
    context::{Item, Recipient, Scope},
    offline::{ApprovalError, ContextLimits, Demo, HandoffError, OfflineReviewer, ProviderError},
};
use zoro_runtime::{PlannerStream, ReviewError, ReviewPool};

fn pool() -> ReviewPool {
    ReviewPool::new(2, Duration::from_secs(8)).unwrap()
}

fn run(test: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(10), test)
                .await
                .unwrap()
        });
}

#[derive(Debug)]
struct Probe(Arc<AtomicUsize>);
impl OfflineReviewer for Probe {
    fn review(&mut self, input: &str) -> Result<String, ProviderError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(input.into())
    }
}

#[test]
fn cancelled_planner_cannot_dispatch() {
    run(async {
        let calls = Arc::new(AtomicUsize::new(0));
        let mut demo = Demo::start(100).unwrap();
        demo.set_reviewer(Probe(calls.clone())).unwrap();
        let mut stream = PlannerStream::start(demo).unwrap();
        stream.next().await.unwrap();
        let demo = stream.cancel().await.unwrap();
        let mut outcome = pool().start(demo, 256).unwrap().finish().await.unwrap();
        assert_eq!(
            outcome.result,
            Err(HandoffError::PlannerNotReady(State::Cancelled))
        );
        assert_eq!(
            outcome.demo.request_edit().unwrap_err(),
            ApprovalError::ReviewRequired
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    });
}

#[test]
fn selected_dispatch_revalidates_and_reuses_the_reply() {
    run(async {
        let scope = Scope {
            project: 1,
            task: 1,
        };
        let note = Item {
            scope,
            source: 1,
            revision: 1,
            recipients: &[Recipient::Reviewer],
            text: "review only",
        };
        let calls = Arc::new(AtomicUsize::new(0));
        let mut demo = Demo::start_selected(
            5,
            ContextLimits {
                planner: 96,
                reviewer: 256,
            },
            scope,
            &[],
            &[note],
        )
        .unwrap();
        demo.set_reviewer(Probe(calls.clone())).unwrap();
        let demo = PlannerStream::start(demo).unwrap().finish().await.unwrap();
        let old = demo.preview_selected(&[1], &[note]).unwrap();
        let new = Item {
            revision: 2,
            text: "new rule",
            ..note
        };
        let pool = pool();
        let stale = pool
            .selected(demo, vec![1], vec![new], old)
            .unwrap()
            .finish()
            .await
            .unwrap();
        assert_eq!(stale.result, Err(HandoffError::PreviewChanged));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        let mut demo = stale.demo;
        for _ in 0..2 {
            let preview = demo.preview_selected(&[1], &[new]).unwrap();
            let expected = preview.packet().text.clone();
            let outcome = pool
                .selected(demo, vec![1], vec![new], preview)
                .unwrap()
                .finish()
                .await
                .unwrap();
            assert_eq!(outcome.result.unwrap(), expected);
            demo = outcome.demo;
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            demo.request_edit().unwrap_err(),
            ApprovalError::ContextRequired
        );
        assert!(demo.request_edit_selected(&[1], &[new]).is_ok());
    });
}

#[derive(Debug)]
struct Slow {
    started: Option<oneshot::Sender<()>>,
    release: std::sync::Mutex<mpsc::Receiver<()>>,
}
impl OfflineReviewer for Slow {
    fn review(&mut self, _: &str) -> Result<String, ProviderError> {
        self.started.take().unwrap().send(()).unwrap();
        self.release
            .get_mut()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        Ok("late reply".into())
    }
}

#[test]
fn a_slow_reviewer_does_not_block_another_conversation() {
    run(async {
        let (started, ready) = oneshot::channel();
        let (release, gate) = mpsc::channel();
        let mut demo = Demo::start(0).unwrap();
        demo.set_reviewer(Slow {
            started: Some(started),
            release: gate.into(),
        })
        .unwrap();
        let demo = PlannerStream::start(demo).unwrap().finish().await.unwrap();
        let pool = pool();
        let slow = pool.start(demo, 256).unwrap();
        ready.await.unwrap();
        let discarded = tokio::spawn(slow.discard());
        let fast = PlannerStream::start(Demo::start(1).unwrap())
            .unwrap()
            .finish()
            .await
            .unwrap();
        assert!(
            pool.start(fast, 256)
                .unwrap()
                .finish()
                .await
                .unwrap()
                .result
                .is_ok()
        );
        assert!(!discarded.is_finished());
        release.send(()).unwrap();
        discarded.await.unwrap().unwrap();
    });
}

#[test]
fn timeout_does_not_free_capacity_while_a_reviewer_is_running() {
    run(async {
        let pool = ReviewPool::new(1, Duration::from_millis(500)).unwrap();
        let other = pool.clone();
        let (started, ready) = oneshot::channel();
        let (release, gate) = mpsc::channel();
        let mut demo = Demo::start(0).unwrap();
        demo.set_reviewer(Slow {
            started: Some(started),
            release: gate.into(),
        })
        .unwrap();
        let demo = PlannerStream::start(demo).unwrap().finish().await.unwrap();
        let slow = pool.start(demo, 256).unwrap();
        ready.await.unwrap();
        assert!(matches!(slow.finish().await, Err(ReviewError::TimedOut)));
        assert_eq!(other.available(), 0);
        let calls = Arc::new(AtomicUsize::new(0));
        let mut waiting = Demo::start(0).unwrap();
        waiting.set_reviewer(Probe(calls.clone())).unwrap();
        let waiting = PlannerStream::start(waiting)
            .unwrap()
            .finish()
            .await
            .unwrap();
        let Err(busy) = other.start(waiting, 256) else {
            panic!("unexpected admission")
        };
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        release.send(()).unwrap();
        while pool.available() == 0 {
            tokio::task::yield_now().await;
        }
        let retry = other.start(*busy.0, 256).unwrap().finish().await.unwrap();
        assert!(retry.result.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    });
}

#[test]
fn invalid_limits_are_rejected() {
    assert!(ReviewPool::new(0, Duration::from_secs(1)).is_none());
    assert!(ReviewPool::new(1, Duration::ZERO).is_none());
    assert!(ReviewPool::new(usize::MAX, Duration::from_secs(1)).is_none());
}

#[derive(Debug)]
struct Broken;
impl OfflineReviewer for Broken {
    fn review(&mut self, _: &str) -> Result<String, ProviderError> {
        Err(ProviderError::Unavailable)
    }
}

#[test]
fn failed_provider_releases_capacity_without_unlocking_an_edit() {
    run(async {
        let pool = ReviewPool::new(1, Duration::from_secs(5)).unwrap();
        let mut demo = Demo::start(0).unwrap();
        demo.set_reviewer(Broken).unwrap();
        let demo = PlannerStream::start(demo).unwrap().finish().await.unwrap();
        let mut outcome = pool.start(demo, 256).unwrap().finish().await.unwrap();
        assert_eq!(
            outcome.result,
            Err(HandoffError::Provider(ProviderError::Unavailable))
        );
        assert_eq!(
            outcome.demo.request_edit().unwrap_err(),
            ApprovalError::ReviewRequired
        );
        assert_eq!(pool.available(), 1);
    });
}
