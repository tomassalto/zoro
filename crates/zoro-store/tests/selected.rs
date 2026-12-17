// SPDX-License-Identifier: MPL-2.0
use zoro_core::{
    context::{Blocked, Item, Recipient::*, Scope},
    offline::{
        ApprovalError, ContextLimits, Decision, Demo, HandoffError, OfflineReviewer, ProviderError,
    },
};
use zoro_store::Archive;

const SCOPE: Scope = Scope {
    project: 1,
    task: 7,
};
const LIMITS: ContextLimits = ContextLimits {
    planner: 80,
    reviewer: 200,
};

#[derive(Debug)]
struct Echo;

impl OfflineReviewer for Echo {
    fn review(&mut self, input: &str) -> Result<String, ProviderError> {
        Ok(format!("Received: {input}"))
    }
}

#[test]
fn alternate_reviewer_receives_only_the_preview_and_its_reply_is_archived() -> rusqlite::Result<()>
{
    let history = [note(2, "correction")];
    let mut demo = Demo::start_selected(10, LIMITS, SCOPE, &[], &history).unwrap();
    demo.set_reviewer(Echo).unwrap();
    while demo.advance().unwrap().is_some() {}
    let preview = demo.preview_selected(&[2], &history).unwrap();
    demo.handoff_selected(&[2], &history, &preview).unwrap();
    let request = demo.request_edit_selected(&[2], &history).unwrap();
    demo.decide(&request, Decision::Deny).unwrap();
    let archive = Archive::open(":memory:")?;
    assert!(archive.save_review(1, &demo)?);
    let saved = archive.load_review(1)?.unwrap();
    assert_eq!(saved.reply, format!("Received: {}", preview.packet().text));
    assert!(!saved.reply.contains("PRIVATE"));
    Ok(())
}

fn note(source: u64, text: &str) -> Item<'_> {
    Item {
        scope: SCOPE,
        source,
        revision: 1,
        recipients: &[Reviewer],
        text,
    }
}

fn completed(history: &[Item<'_>]) -> Demo {
    let mut demo = Demo::start_selected(100, LIMITS, SCOPE, &[], history).unwrap();
    while demo.advance().unwrap().is_some() {}
    demo
}

#[test]
fn selected_inputs_survive_sqlite_round_trip() -> rusqlite::Result<()> {
    let history = [
        Item {
            recipients: &[Planner],
            ..note(1, "planner-only")
        },
        note(2, "old"),
        Item {
            revision: 2,
            ..note(2, "new decision")
        },
        note(3, "optional evidence"),
    ];
    let mut demo = completed(&history);
    let planner = demo.actual_planner_input().to_owned();
    assert!(planner.ends_with("planner-only"));
    assert!(!planner.contains("new decision"));
    assert!(planner.len() <= LIMITS.planner);
    let preview = demo.preview_selected(&[2], &history).unwrap();
    assert_eq!(preview.scope(), SCOPE);
    assert_eq!(preview.recipient(), Reviewer);
    assert_eq!(preview.packet().included, [(2, 2)]);
    assert_eq!(preview.packet().skipped_for_size, [3]);
    assert!(preview.packet().text.ends_with("new decision"));
    assert!(preview.packet().text.len() <= LIMITS.reviewer);
    assert!(!preview.packet().text.contains("planner-only"));
    assert!(!preview.packet().text.contains("PRIVATE"));
    assert_eq!(
        demo.handoff_selected(&[2], &history, &preview)
            .unwrap()
            .input,
        preview.packet().text
    );
    let request = demo.request_edit_selected(&[2], &history).unwrap();
    demo.decide(&request, Decision::Deny).unwrap();
    let archive = Archive::open(":memory:")?;
    assert!(archive.save_review(7, &demo)?);
    let saved = archive.load_review(7)?.unwrap();
    assert_eq!(saved.planner_input, planner);
    assert_eq!(saved.reviewer_input, preview.packet().text);
    assert!(saved.timeline.contains("PRIVATE"));
    Ok(())
}

#[test]
fn corrections_and_revocations_block_stale_previews() {
    let original = note(2, "first");
    let mut demo = completed(&[original]);
    let preview = demo.preview_selected(&[2], &[original]).unwrap();
    assert_eq!(
        demo.handoff(usize::MAX).unwrap_err(),
        HandoffError::ContextRequired
    );
    let changed = Item {
        revision: 2,
        ..note(2, "second")
    };
    assert_eq!(
        demo.handoff_selected(&[2], &[original, changed], &preview)
            .unwrap_err(),
        HandoffError::PreviewChanged
    );
    let revoked = Item {
        recipients: &[],
        ..changed
    };
    assert_eq!(
        demo.handoff_selected(&[2], &[original, revoked], &preview)
            .unwrap_err(),
        HandoffError::Selection(Blocked::Unavailable(2))
    );
    assert_eq!(
        demo.request_edit().unwrap_err(),
        ApprovalError::ReviewRequired
    );
    let fresh = demo.preview_selected(&[2], &[changed]).unwrap();
    demo.handoff_selected(&[2], &[changed], &fresh).unwrap();
}

#[test]
fn base_and_newline_count_towards_each_limit() {
    let planner = Item {
        recipients: &[Planner],
        ..note(1, "12345678901234")
    };
    assert_eq!(
        Demo::start_selected(0, LIMITS, SCOPE, &[1], &[planner]).unwrap_err(),
        HandoffError::Selection(Blocked::OverBudget {
            required: 81,
            limit: 80
        })
    );
    let demo = completed(&[]);
    assert_eq!(
        demo.preview_selected(&[2], &[note(2, "12345678901234")])
            .unwrap_err(),
        HandoffError::Selection(Blocked::OverBudget {
            required: 201,
            limit: 200
        })
    );
}
