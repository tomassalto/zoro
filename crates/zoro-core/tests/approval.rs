// SPDX-License-Identifier: MPL-2.0
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use zoro_core::{
    Run, State,
    context::{Item, Recipient, Scope},
    offline::{
        ApprovalError, ContextLimits, Decision, Demo, HandoffError, OfflineReviewer, ProviderError,
    },
};

const SCOPE: Scope = Scope {
    project: 1,
    task: 1,
};
const LIMITS: ContextLimits = ContextLimits {
    planner: 96,
    reviewer: 256,
};
const REVIEWER: [Recipient; 1] = [Recipient::Reviewer];
const PLANNER: [Recipient; 1] = [Recipient::Planner];
const NOBODY: [Recipient; 0] = [];

fn reviewed() -> Demo {
    let mut demo = Demo::start(2).unwrap();
    while demo.advance().unwrap().is_some() {}
    demo.handoff(256).unwrap();
    demo
}

fn note(source: u64, revision: u64, text: &str) -> Item<'_> {
    Item {
        scope: SCOPE,
        source,
        revision,
        recipients: &REVIEWER,
        text,
    }
}

fn revoked(item: Item<'_>) -> Item<'_> {
    Item {
        revision: item.revision + 1,
        recipients: &NOBODY,
        ..item
    }
}

fn selected_reviewed(history: &[Item<'_>], required: &[u64]) -> Demo {
    let mut demo = Demo::start_selected(2, LIMITS, SCOPE, &[], history).unwrap();
    while demo.advance().unwrap().is_some() {}
    let preview = demo.preview_selected(required, history).unwrap();
    demo.handoff_selected(required, history, &preview).unwrap();
    demo
}

fn selected_unreviewed() -> Demo {
    let mut demo = Demo::start_selected(0, LIMITS, SCOPE, &[], &[]).unwrap();
    while demo.advance().unwrap().is_some() {}
    demo
}

#[derive(Debug)]
struct CountingReviewer(Arc<AtomicUsize>);

impl OfflineReviewer for CountingReviewer {
    fn review(&mut self, input: &str) -> Result<String, ProviderError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(format!("Reviewed: {input}"))
    }
}

fn selected_ready(history: &[Item<'_>]) -> (Demo, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut demo = Demo::start_selected(2, LIMITS, SCOPE, &[], history).unwrap();
    demo.set_reviewer(CountingReviewer(calls.clone())).unwrap();
    while demo.advance().unwrap().is_some() {}
    (demo, calls)
}

#[test]
fn preview_from_another_session_is_rejected_before_dispatch() {
    let history = [note(1, 1, "review only")];
    let mut same_scope = Demo::start_selected(2, LIMITS, SCOPE, &[], &history).unwrap();
    while same_scope.advance().unwrap().is_some() {}
    let foreign_same = same_scope.preview_selected(&[1], &history).unwrap();

    let other_scope = Scope {
        project: 2,
        task: 1,
    };
    let other_history = [Item {
        scope: other_scope,
        ..history[0]
    }];
    let mut different_scope =
        Demo::start_selected(2, LIMITS, other_scope, &[], &other_history).unwrap();
    while different_scope.advance().unwrap().is_some() {}
    let foreign_different = different_scope
        .preview_selected(&[1], &other_history)
        .unwrap();

    assert_eq!(foreign_same.packet(), foreign_different.packet());
    assert_ne!(foreign_same.scope(), foreign_different.scope());
    assert_eq!(foreign_same.recipient(), Recipient::Reviewer);
    let (mut demo, calls) = selected_ready(&history);
    assert_eq!(
        demo.handoff_selected(&[1], &history, &foreign_same)
            .unwrap_err(),
        HandoffError::PreviewChanged
    );
    assert_eq!(
        demo.handoff_selected(&[1], &history, &foreign_different)
            .unwrap_err(),
        HandoffError::PreviewChanged
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);

    let own = demo.preview_selected(&[1], &history).unwrap();
    demo.handoff_selected(&[1], &history, &own).unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn local_retry_reuses_one_review() {
    let history = [note(1, 1, "review only")];
    let (mut demo, calls) = selected_ready(&history);
    let preview = demo.preview_selected(&[1], &history).unwrap();
    let first = demo
        .handoff_selected(&[1], &history, &preview)
        .unwrap()
        .reply
        .clone();
    let second = demo
        .handoff_selected(&[1], &history, &preview)
        .unwrap()
        .reply
        .clone();
    assert_eq!(first, second);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn changed_context_rejects_preview_before_dispatch() {
    let original = note(1, 1, "review only");
    let (mut demo, calls) = selected_ready(&[original]);
    let preview = demo.preview_selected(&[1], &[original]).unwrap();
    let changed = Item {
        revision: 2,
        text: "changed",
        ..original
    };
    assert_eq!(
        demo.handoff_selected(&[1], &[changed], &preview)
            .unwrap_err(),
        HandoffError::PreviewChanged
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let fresh = demo.preview_selected(&[1], &[changed]).unwrap();
    demo.handoff_selected(&[1], &[changed], &fresh).unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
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

#[test]
fn selected_edit_requires_current_context() {
    let history = [note(1, 1, "review only")];
    let mut demo = selected_reviewed(&history, &[1]);
    let request = demo.request_edit_selected(&[1], &history).unwrap();
    assert_eq!(
        demo.decide(&request, Decision::Approve),
        Err(ApprovalError::ContextRequired)
    );
    assert_eq!(
        Run::replay(demo.edit_history()).unwrap().state(),
        State::AwaitingApproval(1)
    );
    demo.decide_selected(&request, Decision::Approve, &[1], &history)
        .unwrap();
    assert_eq!(demo.approved_preview(), Some(request.preview()));
}

#[test]
fn revocation_blocks_request_without_mutating_history() {
    let original = note(1, 1, "review only");
    let mut demo = selected_reviewed(&[original], &[1]);
    let withdrawn = revoked(original);
    assert_eq!(
        demo.request_edit_selected(&[1], &[original, withdrawn])
            .unwrap_err(),
        ApprovalError::ContextChanged
    );
    assert!(demo.edit_history().is_empty());
    assert_eq!(
        demo.request_edit().unwrap_err(),
        ApprovalError::ContextRequired
    );
    assert!(demo.edit_history().is_empty());
}

#[test]
fn pending_edit_allows_denial_or_cancellation_after_revocation() {
    for (decision, state) in [
        (Decision::Deny, State::Failed),
        (Decision::Cancel, State::Cancelled),
    ] {
        let original = note(1, 1, "review only");
        let mut demo = selected_reviewed(&[original], &[1]);
        let request = demo.request_edit_selected(&[1], &[original]).unwrap();
        let pending = demo.edit_history().to_vec();
        let withdrawn = revoked(original);
        assert_eq!(
            demo.decide_selected(&request, Decision::Approve, &[1], &[original, withdrawn])
                .unwrap_err(),
            ApprovalError::ContextChanged
        );
        assert_eq!(demo.edit_history(), pending);
        assert_eq!(
            Run::replay(demo.edit_history()).unwrap().state(),
            State::AwaitingApproval(1)
        );
        demo.decide(&request, decision).unwrap();
        assert_eq!(Run::replay(demo.edit_history()).unwrap().state(), state);
        assert!(demo.approved_preview().is_none());
    }
}

#[test]
fn restored_source_requires_a_new_review_for_the_new_revision() {
    let original = note(1, 1, "review only");
    let mut demo = selected_reviewed(&[original], &[1]);
    let withdrawn = revoked(original);
    assert_eq!(
        demo.request_edit_selected(&[1], &[original, withdrawn])
            .unwrap_err(),
        ApprovalError::ContextChanged
    );
    let restored = Item {
        revision: 3,
        ..original
    };
    assert_eq!(
        demo.request_edit_selected(&[1], &[original, withdrawn, restored])
            .unwrap_err(),
        ApprovalError::ContextChanged
    );
    assert!(demo.edit_history().is_empty());

    let mut fresh = selected_reviewed(&[original, withdrawn, restored], &[1]);
    let request = fresh
        .request_edit_selected(&[1], &[original, withdrawn, restored])
        .unwrap();
    fresh
        .decide_selected(
            &request,
            Decision::Approve,
            &[1],
            &[original, withdrawn, restored],
        )
        .unwrap();
    assert_eq!(fresh.approved_preview(), Some(request.preview()));
}

#[test]
fn optional_items_invalidate_only_when_included() {
    let required = note(1, 1, "review only");
    let optional = note(2, 1, "optional");
    let large = "x".repeat(100);
    let skipped = note(3, 1, &large);
    let history = [required, optional, skipped];

    let mut demo = selected_reviewed(&history, &[1]);
    let changed_text = "y".repeat(100);
    let changed_skipped = note(3, 2, &changed_text);
    let changed = [required, optional, changed_skipped];
    let request = demo.request_edit_selected(&[1], &changed).unwrap();
    demo.decide_selected(&request, Decision::Approve, &[1], &changed)
        .unwrap();

    let mut demo = selected_reviewed(&history, &[1]);
    assert_eq!(
        demo.request_edit_selected(&[1], &[required, optional, skipped, revoked(optional)])
            .unwrap_err(),
        ApprovalError::ContextChanged
    );
    let changed_optional = note(2, 2, "changed optional");
    assert_eq!(
        demo.request_edit_selected(&[1], &[required, changed_optional, skipped])
            .unwrap_err(),
        ApprovalError::ContextChanged
    );
    assert!(demo.edit_history().is_empty());
}

#[test]
fn planner_only_and_other_scope_changes_do_not_invalidate() {
    let required = note(1, 1, "review only");
    let planner_only = Item {
        recipients: &PLANNER,
        ..note(2, 1, "planner only")
    };
    let other_scope = Item {
        scope: Scope {
            project: 2,
            task: 1,
        },
        ..note(3, 1, "other scope")
    };
    let history = [required, planner_only, other_scope];
    let mut demo = selected_reviewed(&history, &[1]);
    let changed_planner = Item {
        revision: 2,
        ..planner_only
    };
    let changed_other = Item {
        revision: 2,
        ..other_scope
    };
    let changed = [required, changed_planner, changed_other];
    let request = demo.request_edit_selected(&[1], &changed).unwrap();
    demo.decide_selected(&request, Decision::Approve, &[1], &changed)
        .unwrap();
}

#[test]
fn identical_text_from_another_source_is_not_reassigned() {
    let first = note(1, 1, "same text");
    let mut demo = selected_reviewed(&[first], &[1]);
    let second = note(2, 1, "same text");
    let preview = demo.preview_selected(&[2], &[second]).unwrap();
    assert_eq!(
        demo.handoff_selected(&[2], &[second], &preview)
            .unwrap_err(),
        HandoffError::PreviewChanged
    );
    assert_eq!(
        demo.request_edit_selected(&[2], &[second]).unwrap_err(),
        ApprovalError::ContextChanged
    );
    assert!(demo.edit_history().is_empty());
    let request = demo.request_edit_selected(&[1], &[first]).unwrap();
    demo.decide_selected(&request, Decision::Approve, &[1], &[first])
        .unwrap();
}

#[test]
fn legacy_edit_methods_require_context_for_selected_reviews() {
    let mut unreviewed = selected_unreviewed();
    assert_eq!(
        unreviewed.request_edit().unwrap_err(),
        ApprovalError::ReviewRequired
    );
    assert_eq!(
        unreviewed.request_edit_selected(&[], &[]).unwrap_err(),
        ApprovalError::ReviewRequired
    );

    let history = [note(1, 1, "review only")];
    let mut demo = selected_reviewed(&history, &[1]);
    assert_eq!(
        demo.request_edit().unwrap_err(),
        ApprovalError::ContextRequired
    );
    assert!(demo.edit_history().is_empty());
    let request = demo.request_edit_selected(&[1], &history).unwrap();
    let pending = demo.edit_history().to_vec();
    assert_eq!(
        demo.decide(&request, Decision::Approve),
        Err(ApprovalError::ContextRequired)
    );
    assert_eq!(demo.edit_history(), pending);
    demo.decide(&request, Decision::Deny).unwrap();
    assert_eq!(
        Run::replay(demo.edit_history()).unwrap().state(),
        State::Failed
    );
}

#[test]
fn conflicting_grants_at_the_same_revision_cannot_authorize_an_edit() {
    let original = note(1, 1, "review only");
    let mut demo = selected_reviewed(&[original], &[1]);
    let conflict = Item {
        recipients: &NOBODY,
        ..original
    };
    assert_eq!(
        demo.request_edit_selected(&[1], &[original, conflict])
            .unwrap_err(),
        ApprovalError::ContextChanged
    );
    assert!(demo.edit_history().is_empty());
}

#[test]
fn selected_approval_checks_request_identity_and_is_final() {
    let history = [note(1, 1, "review only")];
    let mut demo = selected_reviewed(&history, &[1]);
    let request = demo.request_edit_selected(&[1], &history).unwrap();
    let foreign = selected_reviewed(&history, &[1])
        .request_edit_selected(&[1], &history)
        .unwrap();
    let pending = demo.edit_history().to_vec();
    assert_eq!(
        demo.decide_selected(&foreign, Decision::Approve, &[1], &history),
        Err(ApprovalError::StaleRequest)
    );
    assert_eq!(demo.edit_history(), pending);
    demo.decide_selected(&request, Decision::Approve, &[1], &history)
        .unwrap();
    let approved = demo.edit_history().to_vec();
    assert_eq!(
        demo.decide_selected(
            &request,
            Decision::Cancel,
            &[1],
            &[history[0], revoked(history[0])]
        ),
        Err(ApprovalError::StaleRequest)
    );
    assert_eq!(demo.edit_history(), approved);
    assert_eq!(demo.approved_preview(), Some(request.preview()));
}
