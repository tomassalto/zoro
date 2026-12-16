// SPDX-License-Identifier: MPL-2.0
use zoro_core::{
    Event, State,
    offline::{Chunk, Demo, HandoffError},
};

#[test]
fn cancellation_freezes_output_at_every_boundary() {
    for delivered in 0..=5 {
        let mut demo = Demo::start(2).unwrap();
        for _ in 0..delivered {
            assert!(demo.advance().unwrap().is_some());
        }
        let partial = demo.timeline();
        demo.planner_event(Event::Cancel).unwrap();
        for state in [State::Cancelling, State::Cancelled] {
            assert_eq!(demo.planner_state(), state);
            assert_eq!(demo.advance().unwrap(), None);
            assert!(demo.planner_event(Event::Complete).is_err());
            assert_eq!(demo.timeline(), partial);
            assert_eq!(
                demo.handoff(256).unwrap_err(),
                HandoffError::PlannerNotReady(state)
            );
            if state == State::Cancelling {
                demo.planner_event(Event::ConfirmCancelled).unwrap();
            }
        }
    }
}

#[test]
fn pending_approval_pauses_delivery_without_losing_the_next_chunk() {
    let mut demo = Demo::start(0).unwrap();
    assert_eq!(demo.advance().unwrap(), Some(Chunk::Proposal("Proposal: ")));
    demo.planner_event(Event::Request(42)).unwrap();
    assert_eq!(demo.advance().unwrap(), None);
    assert!(demo.planner_event(Event::Approve(41)).is_err());
    assert_eq!(demo.advance().unwrap(), None);
    demo.planner_event(Event::Approve(42)).unwrap();
    assert_eq!(
        demo.advance().unwrap(),
        Some(Chunk::Proposal("check for an existing record "))
    );
}

#[test]
fn repeated_streams_match_one_shot_without_forwarding_logs() {
    for _ in 0..2 {
        let mut direct = Demo::start(2).unwrap();
        direct.planner_event(Event::Complete).unwrap();
        let mut demo = Demo::start(2).unwrap();
        let mut proposal = String::new();
        let mut lines = 0;
        while let Some(chunk) = demo.advance().unwrap() {
            match chunk {
                Chunk::Proposal(text) => proposal.push_str(text),
                Chunk::LocalLog(_) => lines += 1,
            }
        }
        assert_eq!(lines, 2);
        assert_eq!(demo.planner_state(), State::Completed);
        assert_eq!(demo.timeline(), direct.timeline());
        let input = &demo.handoff(256).unwrap().input;
        assert!(input.contains(&proposal));
        assert!(!input.contains("PRIVATE"));
        assert_eq!(input, &direct.handoff(256).unwrap().input);
        assert_eq!(demo.timeline(), direct.timeline());
    }
}
