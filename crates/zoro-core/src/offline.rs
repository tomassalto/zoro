// SPDX-License-Identifier: MPL-2.0
//! A single scripted handoff. No provider, credentials or network required.

use crate::{Event, Run, RunError, State};

#[derive(Debug, PartialEq, Eq)]
pub enum HandoffError {
    PlannerNotReady(State),
    OverBudget { required: usize, limit: usize },
    Lifecycle(RunError),
}

/// The only input the scripted reviewer receives, measured in UTF-8 bytes.
#[derive(Debug)]
pub struct Review {
    pub input: String,
    pub reply: &'static str,
    pub run: Run,
}

/// Synthetic data belonging to one task. The log stays in the local timeline.
#[derive(Debug)]
pub struct Demo {
    planner: Run,
    local_log: String,
    review: Option<Review>,
}

const REQUEST: &str = "Goal: prevent duplicate records.\nPinned: preserve the public API.\n";
const PROPOSAL: &str = "Proposal: check for an existing record before inserting.\n";
const REFERENCE: &str = "Evidence: log #1 (local only).\nReview: check concurrent writes.";

impl Demo {
    pub fn start(log_lines: usize) -> Result<Self, RunError> {
        let planner = Run::replay(&[Event::Enqueue, Event::Start])?;
        Ok(Self {
            planner,
            local_log: "PRIVATE: synthetic test output\n".repeat(log_lines),
            review: None,
        })
    }

    pub fn planner_event(&mut self, event: Event) -> Result<(), RunError> {
        self.planner.apply(event)
    }

    pub fn timeline(&self) -> String {
        let proposal = if self.planner.state() == State::Completed {
            PROPOSAL
        } else {
            ""
        };
        format!("{REQUEST}{proposal}{}{REFERENCE}", self.local_log)
    }

    /// A retry returns the same review. A rejected dispatch creates no run.
    pub fn handoff(&mut self, limit: usize) -> Result<&Review, HandoffError> {
        let state = self.planner.state();
        if state != State::Completed {
            return Err(HandoffError::PlannerNotReady(state));
        }
        let input = format!("{REQUEST}{PROPOSAL}{REFERENCE}");
        if input.len() > limit {
            return Err(HandoffError::OverBudget {
                required: input.len(),
                limit,
            });
        }
        match &mut self.review {
            Some(review) => Ok(review),
            slot @ None => {
                Ok(slot.insert(scripted_review(input).map_err(HandoffError::Lifecycle)?))
            }
        }
    }
}

fn scripted_review(input: String) -> Result<Review, RunError> {
    let run = Run::replay(&[Event::Enqueue, Event::Start, Event::Complete])?;
    Ok(Review {
        input,
        reply: "Two writers can pass the check. Enforce uniqueness at insert time.",
        run,
    })
}
