// SPDX-License-Identifier: MPL-2.0
use zoro_core::offline::{ApprovalError, ContextLimits, Demo, HandoffError};

#[test]
fn unused_reviewer_capacity_cannot_fund_the_planner() {
    let required = Demo::planner_input().len();
    let limits = ContextLimits {
        planner: required - 1,
        reviewer: usize::MAX,
    };
    assert_eq!(
        Demo::start_with_limits(0, limits).unwrap_err(),
        HandoffError::OverBudget {
            required,
            limit: required - 1
        }
    );
}

#[test]
fn oversized_review_never_unlocks_an_edit() {
    let limits = ContextLimits {
        planner: usize::MAX,
        reviewer: 185,
    };
    let mut demo = Demo::start_with_limits(0, limits).unwrap();
    while demo.advance().unwrap().is_some() {}
    assert_eq!(
        demo.handoff(usize::MAX).unwrap_err(),
        HandoffError::OverBudget {
            required: 186,
            limit: 185
        }
    );
    assert_eq!(
        demo.request_edit().unwrap_err(),
        ApprovalError::ReviewRequired
    );
}

#[test]
fn exact_limits_preserve_pins_and_preview_has_no_side_effects() {
    let limits = ContextLimits {
        planner: Demo::planner_input().len(),
        reviewer: 186,
    };
    let mut demo = Demo::start_with_limits(10_000, limits).unwrap();
    assert!(matches!(
        demo.review_input(186),
        Err(HandoffError::PlannerNotReady(_))
    ));
    while demo.advance().unwrap().is_some() {}
    let preview = demo.review_input(186).unwrap();
    assert!(preview.starts_with(Demo::planner_input()));
    assert!(preview.contains("Pinned: preserve the public API."));
    assert!(!preview.contains("PRIVATE"));
    assert_eq!(
        demo.request_edit().unwrap_err(),
        ApprovalError::ReviewRequired
    );
    assert!(demo.handoff(185).is_err());
    assert_eq!(demo.handoff(186).unwrap().input, preview);
    assert!(demo.handoff(185).is_err());
}
