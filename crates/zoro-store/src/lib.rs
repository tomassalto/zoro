// SPDX-License-Identifier: MPL-2.0
//! Read-only snapshots of synthetic offline conversations.
#![forbid(unsafe_code)]

use rusqlite::{Connection, OptionalExtension, Result};
use std::path::Path;
use zoro_core::{Event, Run, State, offline::Demo};

mod history;
mod review;
pub use review::{ArchivedReview, Outcome};

pub struct Archive(Connection);

/// A transcript has no live agent, permission token or resume operation.
#[derive(Debug, PartialEq, Eq)]
pub struct CancelledTranscript {
    pub timeline: String,
    /// Older snapshots have no recorded lifecycle.
    pub events: Option<Vec<Event>>,
}

impl Archive {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute(
            "CREATE TABLE IF NOT EXISTS cancelled_planners_v1 (
                conversation_id INTEGER PRIMARY KEY,
                timeline TEXT NOT NULL
            ) STRICT",
            [],
        )?;
        db.execute(
            "CREATE TABLE IF NOT EXISTS planner_history_v1 (
                conversation_id INTEGER PRIMARY KEY REFERENCES cancelled_planners_v1,
                events TEXT NOT NULL
            ) STRICT",
            [],
        )?;
        db.execute_batch(include_str!("review.sql"))?;
        Ok(Self(db))
    }

    /// Return false until cancellation is confirmed. Duplicate IDs fail
    /// instead of replacing an existing conversation.
    pub fn save_cancelled(&self, id: i64, demo: &Demo) -> Result<bool> {
        if demo.planner_state() != State::Cancelled {
            return Ok(false);
        }
        let tx = self.0.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO cancelled_planners_v1 VALUES (?1, ?2)",
            rusqlite::params![id, demo.timeline()],
        )?;
        tx.execute(
            "INSERT INTO planner_history_v1 VALUES (?1, ?2)",
            rusqlite::params![id, history::encode(demo.planner_history())],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn load(&self, id: i64) -> Result<Option<CancelledTranscript>> {
        self.0
            .query_row(
                "SELECT timeline, events FROM cancelled_planners_v1
                 LEFT JOIN planner_history_v1 USING (conversation_id)
                 WHERE conversation_id = ?1",
                [id],
                |row| {
                    Ok(CancelledTranscript {
                        timeline: row.get(0)?,
                        events: row
                            .get::<_, Option<String>>(1)?
                            .map(|text| history::decode(&text))
                            .transpose()?,
                    })
                },
            )
            .optional()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_text_is_readable_but_invalid_events_are_rejected() -> Result<()> {
        let archive = Archive::open(":memory:")?;
        archive
            .0
            .execute("INSERT INTO cancelled_planners_v1 VALUES (1, 'legacy')", [])?;
        let old = archive.load(1)?.unwrap();
        assert_eq!(old.timeline, "legacy");
        assert_eq!(old.events, None);
        for bad in [
            "enqueue\nstart",
            "enqueue\nstart\ncancelled",
            "unknown",
            "enqueue\nstart\ncomplete",
            "enqueue\nstart\nrequest:x",
        ] {
            archive.0.execute(
                "INSERT OR REPLACE INTO planner_history_v1 VALUES (1, ?1)",
                [bad],
            )?;
            assert!(archive.load(1).is_err());
        }
        Ok(())
    }

    #[test]
    fn failed_history_write_rolls_back_the_transcript() -> Result<()> {
        let archive = Archive::open(":memory:")?;
        archive.0.execute_batch(
            "CREATE TRIGGER reject_write BEFORE INSERT ON planner_history_v1
            BEGIN SELECT RAISE(ABORT, 'simulated failure'); END;",
        )?;
        let mut demo = Demo::start(1).unwrap();
        for event in [Event::Cancel, Event::ConfirmCancelled] {
            demo.planner_event(event).unwrap();
        }
        assert!(archive.save_cancelled(1, &demo).is_err());
        assert_eq!(archive.load(1)?, None);
        Ok(())
    }

    #[test]
    fn replay_keeps_approval_ids_and_cancellation_terminal() -> Result<()> {
        let archive = Archive::open(":memory:")?;
        let mut demo = Demo::start(1).unwrap();
        for event in [
            Event::Request(u64::MAX),
            Event::Approve(u64::MAX),
            Event::Request(2),
            Event::Cancel,
            Event::ConfirmCancelled,
        ] {
            demo.planner_event(event).unwrap();
        }
        assert!(archive.save_cancelled(1, &demo)?);
        let events = archive.load(1)?.unwrap().events.unwrap();
        assert_eq!(events, demo.planner_history());
        let mut run = Run::replay(&events).unwrap();
        assert!(run.apply(Event::Approve(2)).is_err());
        assert_eq!(run.state(), State::Cancelled);
        Ok(())
    }

    #[test]
    fn only_confirmed_cancellations_are_archived() -> Result<()> {
        let archive = Archive::open(":memory:")?;
        let mut demo = Demo::start(0).unwrap();
        assert!(!archive.save_cancelled(1, &demo)?);
        demo.planner_event(Event::Cancel).unwrap();
        assert!(!archive.save_cancelled(1, &demo)?);
        assert_eq!(archive.load(1)?, None);
        Ok(())
    }

    #[test]
    fn reopen_preserves_partial_text_and_rejects_overwrites() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "zoro-{}-{}.sqlite",
            std::process::id(),
            std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos()
        ));
        let cancelled = |chunks| {
            let mut demo = Demo::start(4).unwrap();
            for _ in 0..chunks {
                demo.advance().unwrap();
            }
            demo.planner_event(Event::Cancel).unwrap();
            demo.planner_event(Event::ConfirmCancelled).unwrap();
            demo
        };
        let archive = Archive::open(&path)?;
        assert!(archive.save_cancelled(1, &cancelled(1))?);
        let demo = cancelled(4);
        assert!(archive.save_cancelled(1, &demo).is_err());
        assert!(archive.save_cancelled(2, &demo)?);
        drop(archive);
        let reopened = Archive::open(&path)?;
        assert!(reopened.load(1)?.unwrap().timeline.ends_with("Proposal: "));
        assert_eq!(reopened.load(2)?.unwrap().timeline, demo.timeline());
        assert_eq!(
            reopened.load(2)?.unwrap().events.as_deref(),
            Some(demo.planner_history())
        );
        assert_eq!(reopened.load(3)?, None);
        drop(reopened);
        std::fs::remove_file(path).unwrap();
        Ok(())
    }
}
