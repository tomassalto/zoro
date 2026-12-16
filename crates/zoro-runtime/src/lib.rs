// SPDX-License-Identifier: MPL-2.0
//! Independent Tokio tasks for synthetic planner streams. No provider I/O.
#![forbid(unsafe_code)]

pub mod ipc;
mod review;
pub use review::{Busy, ReviewError, ReviewOutcome, ReviewPool, ReviewTask};

use tokio::{
    sync::mpsc,
    task::{JoinError, JoinHandle},
};
use zoro_core::{
    Event, RunError, State,
    offline::{Chunk, Demo},
};

#[derive(Debug)]
pub enum StreamError {
    NotRunning(State),
    Lifecycle(RunError),
    Worker(JoinError),
}

/// One consumer per planner. Dropping the handle closes the output channel.
pub struct PlannerStream {
    chunks: mpsc::Receiver<Chunk>,
    worker: JoinHandle<Result<Demo, RunError>>,
}

impl PlannerStream {
    /// Call inside a Tokio runtime. The worker exclusively owns the running demo.
    pub fn start(demo: Demo) -> Result<Self, StreamError> {
        if demo.planner_state() != State::Running {
            return Err(StreamError::NotRunning(demo.planner_state()));
        }
        let (out, chunks) = mpsc::channel(1);
        let worker = tokio::spawn(produce(demo, out));
        Ok(Self { chunks, worker })
    }

    pub async fn next(&mut self) -> Option<Chunk> {
        self.chunks.recv().await
    }

    /// Drain remaining output and recover the demo for a subsequent handoff.
    pub async fn finish(mut self) -> Result<Demo, StreamError> {
        while self.next().await.is_some() {}
        self.worker
            .await
            .map_err(StreamError::Worker)?
            .map_err(StreamError::Lifecycle)
    }

    /// Wait for termination. An already completed demo stays completed.
    pub async fn cancel(mut self) -> Result<Demo, StreamError> {
        self.chunks.close();
        self.worker
            .await
            .map_err(StreamError::Worker)?
            .map_err(StreamError::Lifecycle)
    }
}

async fn produce(mut demo: Demo, out: mpsc::Sender<Chunk>) -> Result<Demo, RunError> {
    // Reserve before advancing so an unread stream can be ahead by at most one chunk.
    while let Ok(permit) = out.reserve().await {
        match demo.advance()? {
            Some(chunk) => permit.send(chunk),
            None => return Ok(demo),
        }
    }
    demo.planner_event(Event::Cancel)?;
    demo.planner_event(Event::ConfirmCancelled)?;
    Ok(demo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::{Duration, timeout};
    use zoro_core::offline::HandoffError;

    fn run(test: impl Future<Output = ()>) {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(async { timeout(Duration::from_secs(5), test).await.unwrap() });
    }

    #[test]
    fn blocked_consumer_does_not_stall_another_planner() {
        run(async {
            let mut slow = PlannerStream::start(Demo::start(10000).unwrap()).unwrap();
            assert_eq!(slow.next().await, Some(Chunk::Proposal("Proposal: ")));
            while slow.chunks.is_empty() {
                tokio::task::yield_now().await;
            }
            let fast = PlannerStream::start(Demo::start(2).unwrap()).unwrap();
            let mut completed = fast.finish().await.unwrap();
            assert_eq!(completed.planner_state(), State::Completed);
            assert!(!completed.handoff(256).unwrap().input.contains("PRIVATE"));
            assert_eq!(slow.chunks.len(), 1);
            let mut cancelled = slow.cancel().await.unwrap();
            assert_eq!(cancelled.planner_state(), State::Cancelled);
            assert!(
                cancelled
                    .timeline()
                    .ends_with("check for an existing record ")
            );
            assert_eq!(cancelled.advance().unwrap(), None);
            assert!(matches!(
                cancelled.handoff(256),
                Err(HandoffError::PlannerNotReady(State::Cancelled))
            ));
        });
    }

    #[test]
    fn preserves_order_and_never_restarts_completed_work() {
        run(async {
            let mut stream = PlannerStream::start(Demo::start(5).unwrap()).unwrap();
            let mut direct = Demo::start(5).unwrap();
            while let Some(expected) = direct.advance().unwrap() {
                assert_eq!(stream.next().await, Some(expected));
            }
            assert_eq!(stream.next().await, None);
            let done = stream.cancel().await.unwrap();
            assert_eq!(done.timeline(), direct.timeline());
            assert!(matches!(
                PlannerStream::start(done),
                Err(StreamError::NotRunning(State::Completed))
            ));
        });
    }

    #[test]
    fn cancellation_before_first_poll_wins_over_ready_capacity() {
        run(async {
            let stream = PlannerStream::start(Demo::start(1).unwrap()).unwrap();
            let demo = stream.cancel().await.unwrap();
            assert_eq!(demo.planner_state(), State::Cancelled);
            assert!(!demo.timeline().contains("Proposal:"));
        });
    }
}
