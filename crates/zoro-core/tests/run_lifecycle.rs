// SPDX-License-Identifier: MPL-2.0
use zoro_core::{Event, Event::*, Run, RunError, State};

const ACTIVE: &[Event] = &[Enqueue, Start];
const WAITING: &[Event] = &[Enqueue, Start, Request(7)];

fn reject(run: &mut Run, event: Event) {
    let before = (run.state(), run.history().to_vec());
    assert!(
        run.apply(event).is_err(),
        "accepted {event:?} in {:?}",
        before.0
    );
    assert_eq!(
        (run.state(), run.history()),
        (before.0, before.1.as_slice())
    );
}

#[test]
fn replay_restores_every_prefix_and_rejects_invalid_history() {
    let mut run = Run::default();
    assert_eq!(run.state(), State::Created);
    for (event, expected) in [
        (Enqueue, State::Queued),
        (Start, State::Running),
        (Request(1), State::AwaitingApproval(1)),
        (Approve(1), State::Running),
        (Complete, State::Completed),
    ] {
        run.apply(event).unwrap();
        assert_eq!(run.state(), expected);
        let copy = Run::replay(run.history()).unwrap();
        assert_eq!(copy.state(), expected);
        assert_eq!(copy.history(), run.history());
    }
    assert_eq!(
        Run::replay(&[Enqueue, Start, Start]).unwrap_err(),
        RunError::InvalidTransition {
            state: State::Running,
            event: Start
        }
    );
}

#[test]
fn cancelled_approval_cannot_restart_work() {
    let mut run = Run::replay(WAITING).unwrap();
    run.apply(Cancel).unwrap();
    assert_eq!(run.state(), State::Cancelling);
    for event in [Cancel, Complete, Approve(7), Deny(7), Fail] {
        reject(&mut run, event);
    }
    run.apply(ConfirmCancelled).unwrap();
    assert_eq!(
        Run::replay(run.history()).unwrap().state(),
        State::Cancelled
    );
}

#[test]
fn replay_cannot_reuse_an_approval_while_cancelling() {
    let mut history = WAITING.to_vec();
    history.push(Cancel);
    let mut restored = Run::replay(&history).unwrap();
    reject(&mut restored, Approve(7));
    restored.apply(ConfirmCancelled).unwrap();
    assert_eq!(restored.state(), State::Cancelled);

    history.push(Approve(7));
    assert_eq!(
        Run::replay(&history).unwrap_err(),
        RunError::InvalidTransition {
            state: State::Cancelling,
            event: Approve(7),
        }
    );
}

#[test]
fn approval_ids_cannot_be_recycled_after_replay() {
    let mut run = Run::replay(&[Enqueue, Start, Request(7), Approve(7)]).unwrap();
    assert_eq!(run.apply(Request(7)), Err(RunError::ReusedApproval(7)));
    assert_eq!(run.history().len(), 4);
    run.apply(Request(8)).unwrap();
    for event in [Approve(7), Deny(7), Request(8), Complete] {
        reject(&mut run, event);
    }
    run.apply(Deny(8)).unwrap();
    assert_eq!(run.state(), State::Failed);
    assert_eq!(run.history().last(), Some(&Deny(8)));
}

#[test]
fn cancellation_only_waits_for_started_work() {
    for prefix in [&[][..], &[Enqueue]] {
        let mut run = Run::replay(prefix).unwrap();
        run.apply(Cancel).unwrap();
        assert_eq!(run.state(), State::Cancelled);
    }
    let mut run = Run::replay(ACTIVE).unwrap();
    reject(&mut run, ConfirmCancelled);
    run.apply(Cancel).unwrap();
    assert_eq!(run.state(), State::Cancelling);
}

#[test]
fn terminal_states_are_absorbing() {
    for (last, expected) in [
        (Complete, State::Completed),
        (Fail, State::Failed),
        (Cancel, State::Cancelled),
    ] {
        let mut run = Run::replay(ACTIVE).unwrap();
        run.apply(last).unwrap();
        if last == Cancel {
            run.apply(ConfirmCancelled).unwrap();
        }
        assert_eq!(run.state(), expected);
        for event in [
            Enqueue,
            Start,
            Request(9),
            Approve(9),
            Deny(9),
            Cancel,
            ConfirmCancelled,
            Complete,
            Fail,
        ] {
            reject(&mut run, event);
        }
    }
}
