// SPDX-License-Identifier: MPL-2.0
use super::{Demo, Event, Run, RunError, State};
use std::sync::Arc;

/// Clones identify the same request within this process. This is not authentication.
#[derive(Debug, Clone)]
pub struct EditRequest(Arc<str>);

impl EditRequest {
    pub fn preview(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Decision {
    Approve,
    Deny,
    Cancel,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ApprovalError {
    ReviewRequired,
    AlreadyRequested,
    StaleRequest,
    Lifecycle(RunError),
}

impl Demo {
    pub fn request_edit(&mut self) -> Result<EditRequest, ApprovalError> {
        if self.completed_review().is_none() {
            return Err(ApprovalError::ReviewRequired);
        }
        if self.edit.is_some() {
            return Err(ApprovalError::AlreadyRequested);
        }
        let run = Run::replay(&[Event::Enqueue, Event::Start, Event::Request(1)])
            .map_err(ApprovalError::Lifecycle)?;
        let request = EditRequest(Arc::from(
            "CREATE UNIQUE INDEX records_key ON records(record_key);",
        ));
        self.edit = Some((request.clone(), run));
        Ok(request)
    }

    /// Called by the simulated human control, never by the reviewer.
    pub fn decide(
        &mut self,
        request: &EditRequest,
        decision: Decision,
    ) -> Result<(), ApprovalError> {
        let Some((pending, run)) = &mut self.edit else {
            return Err(ApprovalError::StaleRequest);
        };
        // Equal SQL text in two conversations must not grant shared consent.
        if !Arc::ptr_eq(&pending.0, &request.0) || run.state() != State::AwaitingApproval(1) {
            return Err(ApprovalError::StaleRequest);
        }
        let events: &[Event] = match decision {
            Decision::Approve => &[Event::Approve(1), Event::Complete],
            Decision::Deny => &[Event::Deny(1)],
            Decision::Cancel => &[Event::Cancel, Event::ConfirmCancelled],
        };
        for &event in events {
            run.apply(event).map_err(ApprovalError::Lifecycle)?;
        }
        Ok(())
    }

    pub fn edit_history(&self) -> &[Event] {
        self.edit.as_ref().map_or(&[], |(_, run)| run.history())
    }

    pub fn approved_preview(&self) -> Option<&str> {
        let (request, run) = self.edit.as_ref()?;
        (run.state() == State::Completed).then(|| request.preview())
    }
}
