// SPDX-License-Identifier: MPL-2.0
//! Trusted, synchronous fixtures only. A trait is not an isolation boundary.
use super::{Demo, Event, HandoffError, Review, Run};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderError {
    Unavailable,
    EmptyReply,
}

/// Implementations receive only the validated reviewer input. No tool handles.
pub trait OfflineReviewer: std::fmt::Debug + Send + Sync {
    fn review(&mut self, input: &str) -> Result<String, ProviderError>;
}

#[derive(Debug)]
pub struct ScriptedReviewer;

impl OfflineReviewer for ScriptedReviewer {
    fn review(&mut self, _input: &str) -> Result<String, ProviderError> {
        Ok("Two writers can pass the check. Enforce uniqueness at insert time.".into())
    }
}

#[derive(Debug)]
pub(super) enum ReviewStage {
    Ready(Box<dyn OfflineReviewer>),
    Failed(ProviderError),
    Completed(Review),
}

impl Demo {
    /// Bind a trusted fixture before planner output or any preview.
    pub fn set_reviewer(
        &mut self,
        reviewer: impl OfflineReviewer + 'static,
    ) -> Result<(), HandoffError> {
        if !self.proposal.is_empty() || self.planner_history() != [Event::Enqueue, Event::Start] {
            return Err(HandoffError::ReviewerLocked);
        }
        self.reviewer = ReviewStage::Ready(Box::new(reviewer));
        Ok(())
    }

    pub(super) fn completed_review(&self) -> Option<&Review> {
        match &self.reviewer {
            ReviewStage::Completed(review) => Some(review),
            _ => None,
        }
    }

    pub(super) fn dispatch(&mut self, input: String) -> Result<&Review, HandoffError> {
        if let ReviewStage::Ready(provider) = &mut self.reviewer {
            let mut run =
                Run::replay(&[Event::Enqueue, Event::Start]).map_err(HandoffError::Lifecycle)?;
            let result = provider.review(&input).and_then(|reply| {
                if reply.trim().is_empty() {
                    Err(ProviderError::EmptyReply)
                } else {
                    Ok(reply)
                }
            });
            self.reviewer = match result {
                Ok(reply) => {
                    run.apply(Event::Complete)
                        .map_err(HandoffError::Lifecycle)?;
                    ReviewStage::Completed(Review {
                        input: input.clone(),
                        reply,
                        run,
                    })
                }
                Err(error) => {
                    run.apply(Event::Fail).map_err(HandoffError::Lifecycle)?;
                    ReviewStage::Failed(error)
                }
            };
        }
        match &self.reviewer {
            ReviewStage::Completed(review) if review.input == input => Ok(review),
            ReviewStage::Completed(_) => Err(HandoffError::PreviewChanged),
            ReviewStage::Failed(error) => Err(HandoffError::Provider(*error)),
            ReviewStage::Ready(_) => unreachable!("dispatch always consumes the fixture"),
        }
    }
}
