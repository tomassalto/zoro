// SPDX-License-Identifier: MPL-2.0
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::Semaphore,
    task::{JoinError, JoinHandle, spawn_blocking},
    time::{Instant, timeout_at},
};
use zoro_core::{
    context::Item,
    offline::{Demo, HandoffError, ReviewPreview},
};

/// Ownership returns to the coordinator even if input validation or review fails.
#[derive(Debug)]
pub struct ReviewOutcome {
    pub demo: Demo,
    pub result: Result<String, HandoffError>,
}

/// One explicit offline dispatch. No automatic handoff follows planner completion.
#[must_use = "await finish or discard to observe worker termination"]
pub struct ReviewTask {
    worker: JoinHandle<Option<ReviewOutcome>>,
    deadline: Instant,
}

#[derive(Debug)]
pub enum ReviewError {
    TimedOut,
    Worker(JoinError),
}

/// No provider was called. The caller can retry explicitly with fresh inputs.
#[derive(Debug)]
pub struct Busy(pub Box<Demo>);

/// Clone one coordinator-owned pool to share the same admission limit.
#[derive(Clone)]
pub struct ReviewPool {
    slots: Arc<Semaphore>,
    timeout: Duration,
}

impl ReviewPool {
    pub fn new(capacity: usize, timeout: Duration) -> Option<Self> {
        if capacity == 0 || capacity > Semaphore::MAX_PERMITS || timeout.is_zero() {
            return None;
        }
        Instant::now().checked_add(timeout)?;
        Some(Self {
            slots: Arc::new(Semaphore::new(capacity)),
            timeout,
        })
    }

    pub fn available(&self) -> usize {
        self.slots.available_permits()
    }

    pub fn start(&self, demo: Demo, limit: usize) -> Result<ReviewTask, Busy> {
        self.spawn(demo, move |demo| {
            demo.handoff(limit).map(|r| r.reply.clone())
        })
    }

    /// Only immutable synthetic fixtures cross this worker boundary.
    pub fn selected(
        &self,
        demo: Demo,
        required: Vec<u64>,
        history: Vec<Item<'static>>,
        preview: ReviewPreview,
    ) -> Result<ReviewTask, Busy> {
        self.spawn(demo, move |demo| {
            demo.handoff_selected(&required, &history, &preview)
                .map(|r| r.reply.clone())
        })
    }

    fn spawn(
        &self,
        mut demo: Demo,
        dispatch: impl FnOnce(&mut Demo) -> Result<String, HandoffError> + Send + 'static,
    ) -> Result<ReviewTask, Busy> {
        let Ok(slot) = self.slots.clone().try_acquire_owned() else {
            return Err(Busy(Box::new(demo)));
        };
        let deadline = Instant::now() + self.timeout;
        let worker = spawn_blocking(move || {
            // The blocking job owns capacity even if the async waiter goes away.
            let _slot = slot;
            if Instant::now() >= deadline {
                return None;
            }
            let result = dispatch(&mut demo);
            (Instant::now() < deadline).then_some(ReviewOutcome { demo, result })
        });
        Ok(ReviewTask { worker, deadline })
    }
}

impl ReviewTask {
    /// Requires a Tokio runtime with timers enabled. Expired replies are never returned.
    pub async fn finish(mut self) -> Result<ReviewOutcome, ReviewError> {
        let result = timeout_at(self.deadline, &mut self.worker)
            .await
            .map_err(|_| ReviewError::TimedOut)?
            .map_err(ReviewError::Worker)?;
        result
            .filter(|_| Instant::now() < self.deadline)
            .ok_or(ReviewError::TimedOut)
    }

    /// Cancel queued work if possible. A started blocking call must finish.
    /// Discard the entire demo so a late reply cannot unlock an edit.
    pub async fn discard(mut self) -> Result<(), JoinError> {
        self.worker.abort();
        match (&mut self.worker).await {
            Ok(_) => Ok(()),
            Err(error) if error.is_cancelled() => Ok(()),
            Err(error) => Err(error),
        }
    }
}

impl Drop for ReviewTask {
    fn drop(&mut self) {
        // Tokio can abort queued blocking work, but cannot interrupt a running call.
        self.worker.abort();
    }
}
