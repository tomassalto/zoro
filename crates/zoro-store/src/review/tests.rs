// SPDX-License-Identifier: MPL-2.0
use super::*;
use zoro_core::offline::Decision;

fn finished(decision: Decision) -> Demo {
    let mut demo = Demo::start(100).unwrap();
    while demo.advance().unwrap().is_some() {}
    demo.handoff(256).unwrap();
    let request = demo.request_edit().unwrap();
    demo.decide(&request, decision).unwrap();
    demo
}

#[test]
fn reopen_preserves_messages_inputs_and_all_decisions() -> Result<()> {
    let path = std::env::temp_dir().join(format!(
        "zoro-review-{}-{}.sqlite",
        std::process::id(),
        std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos()
    ));
    let cases = [
        (1, finished(Decision::Approve), Outcome::ApprovedInMemory),
        (2, finished(Decision::Deny), Outcome::Denied),
        (3, finished(Decision::Cancel), Outcome::Cancelled),
    ];
    let db = Archive::open(&path)?;
    for (id, demo, _) in &cases {
        assert!(db.save_review(*id, demo)?);
    }
    drop(db);
    let db = Archive::open(&path)?;
    for (id, demo, expected) in cases {
        let saved = db.load_review(id)?.unwrap();
        let original = demo.exchange().unwrap();
        assert_eq!(saved.outcome, expected);
        assert_eq!(saved.timeline, demo.timeline());
        assert!(saved.timeline.contains("PRIVATE"));
        assert_eq!(saved.planner_input, original.planner_input);
        assert_eq!(saved.proposal, original.proposal);
        assert_eq!(saved.reviewer_input, original.review.input);
        assert!(!saved.reviewer_input.contains("PRIVATE"));
        assert_eq!(saved.reply, original.review.reply);
        assert_eq!(saved.preview, original.preview);
        assert_eq!(saved.planner_events, demo.planner_history());
        assert_eq!(saved.reviewer_events, original.review.run.history());
        assert_eq!(saved.edit_events, demo.edit_history());
    }
    drop(db);
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn no_snapshot_before_decision() -> Result<()> {
    let db = Archive::open(":memory:")?;
    let mut demo = Demo::start(0).unwrap();
    assert!(!db.save_review(1, &demo)?);
    demo.planner_event(Event::Complete).unwrap();
    demo.handoff(256).unwrap();
    assert!(!db.save_review(1, &demo)?);
    demo.request_edit().unwrap();
    assert!(!db.save_review(1, &demo)?);
    assert_eq!(db.load_review(1)?, None);
    Ok(())
}

#[test]
fn ids_are_unique_across_archive_formats() -> Result<()> {
    let db = Archive::open(":memory:")?;
    let mut cancelled = Demo::start(0).unwrap();
    cancelled.planner_event(Event::Cancel).unwrap();
    cancelled.planner_event(Event::ConfirmCancelled).unwrap();
    let reviewed = finished(Decision::Deny);
    assert!(db.save_cancelled(1, &cancelled)?);
    assert!(db.save_review(1, &reviewed).is_err());
    assert!(db.save_review(2, &reviewed)?);
    assert!(db.save_cancelled(2, &cancelled).is_err());
    assert!(db.save_review(2, &finished(Decision::Approve)).is_err());
    assert_eq!(db.load_review(2)?.unwrap().outcome, Outcome::Denied);
    Ok(())
}

#[test]
fn generic_completion_or_failure_is_not_a_decision() -> Result<()> {
    let db = Archive::open(":memory:")?;
    db.save_review(1, &finished(Decision::Approve))?;
    for bad in [
        "enqueue\nstart\ncomplete",
        "enqueue\nstart\nrequest:1\nfail",
        "enqueue\nstart\nrequest:1\napprove:2\ncomplete",
    ] {
        db.0.execute("UPDATE reviews_v1 SET edit_events = ?1", [bad])?;
        assert!(db.load_review(1).is_err());
    }
    Ok(())
}

#[derive(Debug)]
struct MisleadingReviewer;

impl zoro_core::offline::OfflineReviewer for MisleadingReviewer {
    fn review(
        &mut self,
        _: &str,
    ) -> std::result::Result<String, zoro_core::offline::ProviderError> {
        Ok("Approved in memory only".into())
    }
}
#[test]
fn timeline_must_match_the_validated_decision() -> Result<()> {
    let db = Archive::open(":memory:")?;
    db.save_review(1, &finished(Decision::Deny))?;
    db.save_review(2, &finished(Decision::Approve))?;
    db.0.execute(
        "UPDATE reviews_v1 SET timeline = replace(timeline, 'Denied', 'Approved in memory only')
         WHERE conversation_id = 1",
        [],
    )?;
    assert!(db.load_review(1).is_err());
    db.0.execute(
        "UPDATE reviews_v1 SET timeline = replace(timeline, 'Approved in memory only', 'Denied')
         WHERE conversation_id = 2",
        [],
    )?;
    assert!(db.load_review(2).is_err());
    Ok(())
}

#[test]
fn decision_like_agent_text_is_not_treated_as_state() -> Result<()> {
    let mut demo = Demo::start(0).unwrap();
    demo.set_reviewer(MisleadingReviewer).unwrap();
    while demo.advance().unwrap().is_some() {}
    demo.handoff(256).unwrap();
    let request = demo.request_edit().unwrap();
    demo.decide(&request, Decision::Deny).unwrap();
    let db = Archive::open(":memory:")?;
    assert!(db.save_review(1, &demo)?);
    let saved = db.load_review(1)?.unwrap();
    assert_eq!(saved.outcome, Outcome::Denied);
    assert!(
        saved.timeline.contains("Approved in memory only"),
        "timeline: {:?}",
        saved.timeline
    );
    db.0.execute(
        "UPDATE reviews_v1
         SET timeline = substr(timeline, 1, length(timeline) - 7)
         WHERE conversation_id = 1",
        [],
    )?;
    assert!(db.load_review(1).is_err());
    Ok(())
}
