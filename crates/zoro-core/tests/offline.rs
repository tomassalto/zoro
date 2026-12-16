// SPDX-License-Identifier: MPL-2.0
use zoro_core::{
    Event, State,
    offline::{Demo, HandoffError},
};

#[test]
fn local_log_size_never_changes_review_input() {
    let mut baseline = None;
    for lines in [0, 1, 100, 10_000] {
        let mut demo = Demo::start(lines).unwrap();
        demo.planner_event(Event::Complete).unwrap();
        assert_eq!(demo.timeline().matches("PRIVATE").count(), lines);
        let review = demo.handoff(256).unwrap();
        assert_eq!(review.run.state(), State::Completed);
        for required in [
            "prevent duplicate",
            "preserve the public API",
            "Proposal:",
            "log #1",
            "concurrent writes",
        ] {
            assert!(review.input.contains(required));
        }
        assert!(!review.input.contains("PRIVATE"));
        assert_eq!(
            &review.input,
            baseline.get_or_insert_with(|| review.input.clone())
        );
    }
}

#[test]
fn budget_rejects_instead_of_truncating_and_retries_reuse_the_review() {
    let mut demo = Demo::start(5).unwrap();
    demo.planner_event(Event::Complete).unwrap();
    let HandoffError::OverBudget { required, .. } = demo.handoff(0).unwrap_err() else {
        panic!("expected budget rejection");
    };
    assert!(demo.handoff(required - 1).is_err());
    let first = demo.handoff(required).unwrap().input.as_ptr();
    assert_eq!(demo.handoff(required).unwrap().input.as_ptr(), first);
}

#[test]
fn only_success_can_trigger_a_review() {
    for events in [
        vec![],
        vec![Event::Fail],
        vec![Event::Cancel],
        vec![Event::Cancel, Event::ConfirmCancelled],
        vec![Event::Request(3), Event::Deny(3)],
    ] {
        let mut demo = Demo::start(1).unwrap();
        for event in events {
            demo.planner_event(event).unwrap();
        }
        assert!(matches!(
            demo.handoff(256),
            Err(HandoffError::PlannerNotReady(_))
        ));
    }
}
