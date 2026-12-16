// SPDX-License-Identifier: MPL-2.0
use std::collections::HashSet;
use std::fmt;

/// Lifecycle of a single offline run. Approval IDs are scoped to this run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Created,
    Queued,
    Running,
    AwaitingApproval(u64),
    Cancelling,
    Cancelled,
    Completed,
    Failed,
}

/// Ordered inputs from the coordinator. Only accepted events enter the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Enqueue,
    Start,
    Request(u64),
    Approve(u64),
    Deny(u64),
    Cancel,
    ConfirmCancelled,
    Complete,
    Fail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunError {
    InvalidTransition { state: State, event: Event },
    ReusedApproval(u64),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTransition { state, event } => {
                write!(f, "cannot apply {event:?} in {state:?}")
            }
            Self::ReusedApproval(id) => write!(f, "approval ID {id} already used"),
        }
    }
}

impl std::error::Error for RunError {}

/// Pure in-memory model. A caller must authenticate decisions and route
/// events to the correct run before applying them.
#[derive(Debug, Default)]
pub struct Run {
    state: State,
    history: Vec<Event>,
    used_approvals: HashSet<u64>,
}

impl Run {
    pub fn state(&self) -> State {
        self.state
    }
    pub fn history(&self) -> &[Event] {
        &self.history
    }

    /// Apply one event. Rejection leaves all fields unchanged.
    pub fn apply(&mut self, event: Event) -> Result<(), RunError> {
        let state = self.state;
        let target = next(state, event).ok_or(RunError::InvalidTransition { state, event })?;
        if let Event::Request(id) = event
            && !self.used_approvals.insert(id)
        {
            return Err(RunError::ReusedApproval(id));
        }
        self.history.push(event);
        self.state = target;
        Ok(())
    }

    /// Reconstruct a run without invoking any external action.
    pub fn replay(events: &[Event]) -> Result<Self, RunError> {
        let mut run = Self::default();
        for &event in events {
            run.apply(event)?;
        }
        Ok(run)
    }
}

fn next(state: State, event: Event) -> Option<State> {
    match (state, event) {
        (State::Created, Event::Enqueue) => Some(State::Queued),
        (State::Queued, Event::Start) => Some(State::Running),
        (State::Running, Event::Request(id)) => Some(State::AwaitingApproval(id)),
        (State::AwaitingApproval(id), Event::Approve(request_id)) if id == request_id => {
            Some(State::Running)
        }
        (State::AwaitingApproval(id), Event::Deny(request_id)) if id == request_id => {
            Some(State::Failed)
        }
        (State::Created | State::Queued, Event::Cancel) => Some(State::Cancelled),
        (State::Running | State::AwaitingApproval(_), Event::Cancel) => Some(State::Cancelling),
        (State::Cancelling, Event::ConfirmCancelled) => Some(State::Cancelled),
        (State::Running, Event::Complete) => Some(State::Completed),
        (State::Queued | State::Running | State::AwaitingApproval(_), Event::Fail) => {
            Some(State::Failed)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_ends_queued_running_and_waiting_work() {
        for state in [State::Queued, State::Running, State::AwaitingApproval(1)] {
            assert_eq!(next(state, Event::Fail), Some(State::Failed));
        }
    }

    #[test]
    fn rejected_request_does_not_consume_its_id() {
        let mut run = Run::default();
        assert!(run.apply(Event::Request(3)).is_err());
        assert!(run.history().is_empty());
        for event in [Event::Enqueue, Event::Start, Event::Request(3)] {
            run.apply(event).unwrap();
        }
        assert_eq!(run.state(), State::AwaitingApproval(3));
    }
}
