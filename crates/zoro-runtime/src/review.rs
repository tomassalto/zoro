// SPDX-License-Identifier: MPL-2.0
use tokio::task::{JoinError, JoinHandle, spawn_blocking};
use zoro_core::{
    context::{Item, Packet},
    offline::{Demo, HandoffError},
};

/// Ownership returns to the coordinator even if input validation or review fails.
#[derive(Debug)]
pub struct ReviewOutcome {
    pub demo: Demo,
    pub result: Result<String, HandoffError>,
}

/// One explicit offline dispatch. No automatic handoff follows planner completion.
#[must_use = "await finish or discard to observe worker termination"]
pub struct ReviewTask(JoinHandle<ReviewOutcome>);

impl ReviewTask {
    pub fn start(demo: Demo, limit: usize) -> Self {
        Self::spawn(demo, move |demo| {
            demo.handoff(limit).map(|r| r.reply.clone())
        })
    }

    /// Only immutable synthetic fixtures cross this worker boundary.
    pub fn selected(
        demo: Demo,
        required: Vec<u64>,
        history: Vec<Item<'static>>,
        preview: Packet,
    ) -> Self {
        Self::spawn(demo, move |demo| {
            demo.handoff_selected(&required, &history, &preview)
                .map(|r| r.reply.clone())
        })
    }

    fn spawn(
        mut demo: Demo,
        dispatch: impl FnOnce(&mut Demo) -> Result<String, HandoffError> + Send + 'static,
    ) -> Self {
        Self(spawn_blocking(move || {
            let result = dispatch(&mut demo);
            ReviewOutcome { demo, result }
        }))
    }

    pub async fn finish(self) -> Result<ReviewOutcome, JoinError> {
        self.0.await
    }

    /// Cancel queued work if possible. A started blocking call must finish.
    /// Discard the entire demo so a late reply cannot unlock an edit.
    pub async fn discard(self) -> Result<(), JoinError> {
        self.0.abort();
        match self.0.await {
            Ok(_) => Ok(()),
            Err(error) if error.is_cancelled() => Ok(()),
            Err(error) => Err(error),
        }
    }
}
