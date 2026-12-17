// SPDX-License-Identifier: MPL-2.0
use super::{Demo, Event, ReviewProvenance, Run, RunError, State};
use crate::context::Item;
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
    ContextRequired,
    ContextChanged,
    AlreadyRequested,
    StaleRequest,
    Lifecycle(RunError),
}

impl Demo {
    pub fn request_edit(&mut self) -> Result<EditRequest, ApprovalError> {
        if self.completed_review().is_none() {
            return Err(ApprovalError::ReviewRequired);
        }
        if self.selected.is_some() {
            return Err(ApprovalError::ContextRequired);
        }
        if self.edit.is_some() {
            return Err(ApprovalError::AlreadyRequested);
        }
        self.open_edit()
    }

    /// Open a selected edit only while the reviewed context is still current.
    pub fn request_edit_selected(
        &mut self,
        required: &[u64],
        history: &[Item<'_>],
    ) -> Result<EditRequest, ApprovalError> {
        if self.completed_review().is_none() {
            return Err(ApprovalError::ReviewRequired);
        }
        if self.selected.is_none() {
            return Err(ApprovalError::ContextRequired);
        }
        if self.edit.is_some() {
            return Err(ApprovalError::AlreadyRequested);
        }
        self.revalidate_review(required, history)?;
        self.open_edit()
    }

    fn open_edit(&mut self) -> Result<EditRequest, ApprovalError> {
        let run = Run::replay(&[Event::Enqueue, Event::Start, Event::Request(1)])
            .map_err(ApprovalError::Lifecycle)?;
        let request = EditRequest(Arc::from(
            "CREATE UNIQUE INDEX records_key ON records(record_key);",
        ));
        self.edit = Some((request.clone(), run));
        Ok(request)
    }

    fn revalidate_review(
        &self,
        required: &[u64],
        history: &[Item<'_>],
    ) -> Result<(), ApprovalError> {
        let review = self
            .completed_review()
            .ok_or(ApprovalError::ReviewRequired)?;
        let provenance = self
            .selected_review
            .as_ref()
            .ok_or(ApprovalError::ContextRequired)?;
        let current = self
            .preview_selected(required, history)
            .map_err(|_| ApprovalError::ContextChanged)?;
        if current.packet().text != review.input {
            return Err(ApprovalError::ContextChanged);
        }
        let selected = self
            .selected
            .as_ref()
            .ok_or(ApprovalError::ContextRequired)?;
        if provenance != &ReviewProvenance::new(selected.scope, required, current.packet()) {
            return Err(ApprovalError::ContextChanged);
        }
        Ok(())
    }

    /// Called by the simulated human control, never by the reviewer.
    pub fn decide(
        &mut self,
        request: &EditRequest,
        decision: Decision,
    ) -> Result<(), ApprovalError> {
        self.ensure_pending(request)?;
        if matches!(decision, Decision::Approve) && self.selected.is_some() {
            return Err(ApprovalError::ContextRequired);
        }
        self.apply_decision(decision)
    }

    /// Revalidate the reviewed context before approving a selected edit.
    /// Denial and cancellation stay available for a legitimate pending request.
    pub fn decide_selected(
        &mut self,
        request: &EditRequest,
        decision: Decision,
        required: &[u64],
        history: &[Item<'_>],
    ) -> Result<(), ApprovalError> {
        self.ensure_pending(request)?;
        if matches!(decision, Decision::Approve) {
            if self.selected.is_none() {
                return Err(ApprovalError::ContextRequired);
            }
            self.revalidate_review(required, history)?;
        }
        self.apply_decision(decision)
    }

    fn ensure_pending(&self, request: &EditRequest) -> Result<(), ApprovalError> {
        let Some((pending, run)) = &self.edit else {
            return Err(ApprovalError::StaleRequest);
        };
        // Equal SQL text in two conversations must not grant shared consent.
        if !Arc::ptr_eq(&pending.0, &request.0) || run.state() != State::AwaitingApproval(1) {
            return Err(ApprovalError::StaleRequest);
        }
        Ok(())
    }

    fn apply_decision(&mut self, decision: Decision) -> Result<(), ApprovalError> {
        let Some((_, run)) = &mut self.edit else {
            return Err(ApprovalError::StaleRequest);
        };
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
