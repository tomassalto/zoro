// SPDX-License-Identifier: MPL-2.0
use zoro_core::{
    Run, State,
    offline::{ApprovalError, Decision, Demo},
};

fn reviewed() -> Demo {
    let mut demo = Demo::start(2).unwrap();
    while demo.advance().unwrap().is_some() {}
    demo.handoff(256).unwrap();
    demo
}

#[test]
fn blocked_review_cannot_open_an_edit() {
    let mut demo = Demo::start(0).unwrap();
    while demo.advance().unwrap().is_some() {}
    assert!(demo.handoff(1).is_err());
    assert_eq!(
        demo.request_edit().unwrap_err(),
        ApprovalError::ReviewRequired
    );
    assert!(demo.edit_history().is_empty());
}

#[test]
fn identical_previews_do_not_share_consent() {
    let foreign = reviewed().request_edit().unwrap();
    let mut demo = reviewed();
    let own = demo.request_edit().unwrap();
    assert_eq!(foreign.preview(), own.preview());
    let history = demo.edit_history().to_vec();
    assert_eq!(
        demo.decide(&foreign, Decision::Approve),
        Err(ApprovalError::StaleRequest)
    );
    assert_eq!(demo.edit_history(), history);
    assert!(demo.approved_preview().is_none());
    demo.decide(&own, Decision::Approve).unwrap();
    assert_eq!(demo.approved_preview(), Some(own.preview()));
}

#[test]
fn decisions_are_final_and_replayable() {
    for (decision, state, label) in [
        (Decision::Deny, State::Failed, "Denied"),
        (Decision::Cancel, State::Cancelled, "Cancelled"),
        (
            Decision::Approve,
            State::Completed,
            "Approved in memory only",
        ),
    ] {
        let mut demo = reviewed();
        let input = demo.handoff(256).unwrap().input.clone();
        let request = demo.request_edit().unwrap();
        assert!(demo.timeline().ends_with("Pending approval"));
        assert!(demo.approved_preview().is_none());
        demo.decide(&request, decision).unwrap();
        let history = demo.edit_history().to_vec();
        assert_eq!(Run::replay(&history).unwrap().state(), state);
        assert_eq!(
            demo.decide(&request, Decision::Approve),
            Err(ApprovalError::StaleRequest)
        );
        assert_eq!(
            demo.request_edit().unwrap_err(),
            ApprovalError::AlreadyRequested
        );
        assert_eq!(demo.handoff(256).unwrap().input, input);
        assert_eq!(demo.edit_history(), history);
        assert!(demo.timeline().ends_with(label));
        assert_eq!(demo.approved_preview().is_some(), state == State::Completed);
    }
}
