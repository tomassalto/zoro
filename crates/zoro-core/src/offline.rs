// SPDX-License-Identifier: MPL-2.0
//! A single scripted handoff. No live provider, credentials or network required.

use crate::context::{Packet, Scope};
use crate::{Event, Run, RunError, State};
use std::sync::Arc;
mod approval;
mod provider;
use provider::ReviewStage;
pub use provider::{OfflineReviewer, ProviderError, ScriptedReviewer};
mod selected;
pub use approval::{ApprovalError, Decision, EditRequest};
pub use selected::ReviewPreview;

/// Compact, immutable provenance of the selected review input.
/// The review itself owns the text, so this keeps only IDs and revisions.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ReviewProvenance {
    scope: Scope,
    required: Vec<u64>,
    included: Vec<(u64, u64)>,
}

impl ReviewProvenance {
    fn new(scope: Scope, required: &[u64], packet: &Packet) -> Self {
        let mut seen = std::collections::BTreeSet::new();
        Self {
            scope,
            required: required
                .iter()
                .copied()
                .filter(|id| seen.insert(*id))
                .collect(),
            included: packet.included.clone(),
        }
    }
}

/// Per-turn input ceilings for the two scripted participants, in UTF-8 bytes.
#[derive(Debug, Clone, Copy)]
pub struct ContextLimits {
    pub planner: usize,
    pub reviewer: usize,
}

fn check_input(input: &str, limit: usize) -> Result<(), HandoffError> {
    if input.len() > limit {
        return Err(HandoffError::OverBudget {
            required: input.len(),
            limit,
        });
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum HandoffError {
    Provider(ProviderError),
    ReviewerLocked,
    Selection(crate::context::Blocked),
    ContextRequired,
    PreviewChanged,
    PlannerNotReady(State),
    OverBudget { required: usize, limit: usize },
    Lifecycle(RunError),
}

/// The only input the scripted reviewer receives, measured in UTF-8 bytes.
#[derive(Debug)]
pub struct Review {
    pub input: String,
    pub reply: String,
    pub run: Run,
}

/// Selection state bound to one demo by a private identity token.
#[derive(Debug)]
struct Selected {
    scope: Scope,
    packet: Packet,
    token: Arc<()>,
}

/// Synthetic data belonging to one task. The log stays in the local timeline.
#[derive(Debug)]
pub struct Demo {
    selected: Option<Selected>,
    selected_review: Option<ReviewProvenance>,
    planner: Run,
    reviewer_limit: usize,
    proposal: String,
    remaining: std::slice::Iter<'static, &'static str>,
    log_lines: usize,
    emitted_lines: usize,
    reviewer: ReviewStage,
    edit: Option<(EditRequest, Run)>,
}

const REQUEST: &str = "Goal: prevent duplicate records.\nPinned: preserve the public API.\n";
const PARTS: [&str; 3] = [
    "Proposal: ",
    "check for an existing record ",
    "before inserting.\n",
];
const LOG_LINE: &str = "PRIVATE: synthetic test output\n";
const REFERENCE: &str = "Evidence: log #1 (local only).\nReview: check concurrent writes.";

/// Only proposal text is eligible for forwarding. Log output stays local.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chunk {
    Proposal(&'static str),
    LocalLog(&'static str),
}

impl Demo {
    /// Compatibility entry point for fixtures with only a per-call review limit.
    pub fn start(log_lines: usize) -> Result<Self, RunError> {
        Self::start_planner(log_lines, usize::MAX)
    }

    /// Validate the complete request before creating a planner run.
    pub fn start_with_limits(
        log_lines: usize,
        limits: ContextLimits,
    ) -> Result<Self, HandoffError> {
        check_input(Self::planner_input(), limits.planner)?;
        Self::start_planner(log_lines, limits.reviewer).map_err(HandoffError::Lifecycle)
    }

    pub fn planner_input() -> &'static str {
        REQUEST
    }

    fn start_planner(log_lines: usize, reviewer_limit: usize) -> Result<Self, RunError> {
        let planner = Run::replay(&[Event::Enqueue, Event::Start])?;
        Ok(Self {
            selected: None,
            selected_review: None,
            planner,
            reviewer_limit,
            proposal: String::new(),
            remaining: PARTS.iter(),
            log_lines,
            emitted_lines: 0,
            reviewer: ReviewStage::Ready(Box::new(ScriptedReviewer)),
            edit: None,
        })
    }

    pub fn planner_event(&mut self, event: Event) -> Result<(), RunError> {
        self.planner.apply(event)?;
        // Existing one-shot callers explicitly complete the entire fixture.
        if event == Event::Complete {
            for part in self.remaining.by_ref() {
                self.proposal.push_str(part);
            }
            self.emitted_lines = self.log_lines;
        }
        Ok(())
    }

    pub fn planner_state(&self) -> State {
        self.planner.state()
    }

    /// Lifecycle events only. Streamed text belongs to the timeline.
    pub fn planner_history(&self) -> &[Event] {
        self.planner.history()
    }

    /// Inspect the scripted exchange without starting a review or issuing a request.
    pub fn exchange(&self) -> Option<Exchange<'_>> {
        let (request, _) = self.edit.as_ref()?;
        Some(Exchange {
            planner_input: self.actual_planner_input(),
            proposal: &self.proposal,
            review: self.completed_review()?,
            preview: request.preview(),
        })
    }

    /// Pull one chunk per call, without timers or background tasks.
    /// None means paused or finished. Inspect planner_state to distinguish them.
    pub fn advance(&mut self) -> Result<Option<Chunk>, RunError> {
        if self.planner.state() != State::Running {
            return Ok(None);
        }
        if let Some(&part) = self.remaining.next() {
            self.proposal.push_str(part);
            return Ok(Some(Chunk::Proposal(part)));
        }
        if self.emitted_lines < self.log_lines {
            self.emitted_lines += 1;
            return Ok(Some(Chunk::LocalLog(LOG_LINE)));
        }
        self.planner.apply(Event::Complete)?;
        Ok(None)
    }

    pub fn timeline(&self) -> String {
        let log = LOG_LINE.repeat(self.emitted_lines);
        let reference = if self.planner.state() == State::Completed {
            REFERENCE
        } else {
            ""
        };
        let mut text = self.actual_planner_input().to_owned();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&self.proposal);
        text.push_str(&log);
        text.push_str(reference);
        if let Some(review) = self.completed_review() {
            text.push_str("\nSimulated reviewer: ");
            text.push_str(&review.reply);
        } else if let ReviewStage::Failed(reason) = self.reviewer {
            text.push_str(&format!("\nSimulated review failed: {reason:?}"));
        }
        if let Some((request, run)) = &self.edit {
            text.push_str("\nSimulated edit: ");
            text.push_str(request.preview());
            text.push_str(match run.state() {
                State::Completed => "\nApproved in memory only",
                State::Cancelled => "\nCancelled",
                State::Failed => "\nDenied",
                _ => "\nPending approval",
            });
        }
        text
    }

    /// Inspect exactly what would be sent, without creating a reviewer.
    /// A caller can tighten the configured ceiling but cannot raise it.
    pub fn review_input(&self, limit: usize) -> Result<String, HandoffError> {
        if self.selected.is_some() {
            return Err(HandoffError::ContextRequired);
        }
        self.review_base(limit)
    }

    fn review_base(&self, limit: usize) -> Result<String, HandoffError> {
        let state = self.planner.state();
        if state != State::Completed {
            return Err(HandoffError::PlannerNotReady(state));
        }
        let input = format!("{REQUEST}{}{REFERENCE}", self.proposal);
        check_input(&input, limit.min(self.reviewer_limit))?;
        Ok(input)
    }

    /// A retry returns the same review. A rejected dispatch creates no run.
    pub fn handoff(&mut self, limit: usize) -> Result<&Review, HandoffError> {
        let input = self.review_input(limit)?;
        self.dispatch(input)
    }
}

/// Borrowed message data. The approval handle stays inside the demo.
pub struct Exchange<'a> {
    pub planner_input: &'a str,
    pub proposal: &'a str,
    pub review: &'a Review,
    pub preview: &'a str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_counts_utf8_bytes() {
        assert_eq!(
            check_input("á", 1),
            Err(HandoffError::OverBudget {
                required: 2,
                limit: 1
            })
        );
        assert!(check_input("á", 2).is_ok());
    }
}
