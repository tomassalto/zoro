// SPDX-License-Identifier: MPL-2.0
//! A complete synthetic conversation that can be inspected without an AI account.
use std::{error::Error, path::PathBuf};
use zoro_core::{
    Event, State,
    context::{Item, Recipient, Scope},
    offline::{ContextLimits, Decision, Demo},
};
use zoro_store::{Archive, Outcome};

fn fixture_error(error: impl std::fmt::Debug) -> std::io::Error {
    std::io::Error::other(format!("offline fixture failed: {error:?}"))
}

fn main() -> Result<(), Box<dyn Error>> {
    let database_path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/zoro-offline-demo.sqlite"));
    let scope = Scope {
        project: 1,
        task: 1,
    };
    let reviewer = [Recipient::Reviewer];
    let history = [Item {
        scope,
        source: 1,
        revision: 1,
        recipients: &reviewer,
        text: "Synthetic concurrency note: protect the insert with a unique index.",
    }];
    let limits = ContextLimits {
        planner: 512,
        reviewer: 512,
    };
    let mut demo = Demo::start_selected(12, limits, scope, &[], &history).map_err(fixture_error)?;
    while demo.advance().map_err(fixture_error)?.is_some() {}
    let preview = demo
        .preview_selected(&[1], &history)
        .map_err(fixture_error)?;
    let outgoing = preview.packet().text.clone();
    assert!(outgoing.contains("Pinned: preserve the public API."));
    assert!(!outgoing.contains("PRIVATE:"));
    demo.handoff_selected(&[1], &history, &preview)
        .map_err(fixture_error)?;
    let request = demo
        .request_edit_selected(&[1], &history)
        .map_err(fixture_error)?;
    demo.decide(&request, Decision::Deny)
        .map_err(fixture_error)?;

    let mut cancelled = Demo::start(12).map_err(fixture_error)?;
    assert!(cancelled.advance().map_err(fixture_error)?.is_some());
    cancelled
        .planner_event(Event::Cancel)
        .map_err(fixture_error)?;
    cancelled
        .planner_event(Event::ConfirmCancelled)
        .map_err(fixture_error)?;
    assert_eq!(cancelled.planner_state(), State::Cancelled);

    if let Some(parent) = database_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let database = Archive::open(&database_path)?;
    let has_review = database.load_review(1)?.is_some();
    let has_cancelled = database.load(2)?.is_some();
    if has_review != has_cancelled {
        return Err("incomplete offline walkthrough archive".into());
    }
    if !has_review {
        assert!(database.save_review(1, &demo)?);
        assert!(database.save_cancelled(2, &cancelled)?);
    }
    drop(database);
    let reopened = Archive::open(&database_path)?;
    let archived = reopened.load_review(1)?.ok_or("missing review")?;
    let stopped = reopened.load(2)?.ok_or("missing cancelled run")?;
    assert_eq!(archived.outcome, Outcome::Denied);
    assert_eq!(archived.reviewer_input, outgoing);
    assert_eq!(archived.timeline, demo.timeline());
    assert_eq!(stopped.events.as_deref(), Some(cancelled.planner_history()));

    println!("[OFFLINE SIMULATION — planner and reviewer are scripted]");
    println!("SQLite reopened: {}", database_path.display());
    println!("Reviewer received:\n{outgoing}");
    println!("Decision after replay: {:?}", archived.outcome);
    println!("Cancelled run after replay: {:?}", stopped.events);
    Ok(())
}
