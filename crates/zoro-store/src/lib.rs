// SPDX-License-Identifier: MPL-2.0
//! Read-only snapshots of synthetic offline conversations.
#![forbid(unsafe_code)]

use rusqlite::{Connection, OptionalExtension, Result};
use std::path::Path;
use zoro_core::{Event, Run, State, offline::Demo};

mod history;
mod review;
pub use review::{ArchivedReview, Outcome};

/// Explicit version written on new cancellation records; legacy rows keep NULL.
const CANCELLED_FORMAT_VERSION: i64 = 1;

pub struct Archive(Connection);

/// A transcript has no live agent, permission token or resume operation.
#[derive(Debug, PartialEq, Eq)]
pub struct CancelledTranscript {
    pub timeline: String,
    /// `None` only for unversioned legacy snapshots without a history row.
    pub events: Option<Vec<Event>>,
}

impl Archive {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let mut connection = Connection::open(path)?;
        Self::initialize(&mut connection)?;
        Ok(Self(connection))
    }

    fn initialize(connection: &mut Connection) -> Result<()> {
        // Serialize schema inspection and migration, including the review triggers.
        let db = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        db.execute(
            "CREATE TABLE IF NOT EXISTS cancelled_planners_v1 (
                conversation_id INTEGER PRIMARY KEY,
                timeline TEXT NOT NULL,
                format_version INTEGER
            ) STRICT",
            [],
        )?;
        let has_version: bool = db.query_row(
            "SELECT EXISTS (
                SELECT 1 FROM pragma_table_info('cancelled_planners_v1')
                WHERE name = 'format_version'
            )",
            [],
            |row| row.get(0),
        )?;
        if !has_version {
            // Add the nullable version column in place; existing rows stay unversioned.
            db.execute(
                "ALTER TABLE cancelled_planners_v1 ADD COLUMN format_version INTEGER",
                [],
            )?;
        }
        db.execute(
            "CREATE TABLE IF NOT EXISTS planner_history_v1 (
                conversation_id INTEGER PRIMARY KEY REFERENCES cancelled_planners_v1,
                events TEXT NOT NULL
            ) STRICT",
            [],
        )?;
        db.execute_batch(include_str!("review.sql"))?;
        db.commit()
    }

    /// Return false until cancellation is confirmed. Duplicate IDs fail
    /// instead of replacing an existing conversation.
    pub fn save_cancelled(&self, id: i64, demo: &Demo) -> Result<bool> {
        if demo.planner_state() != State::Cancelled {
            return Ok(false);
        }
        let tx = self.0.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO cancelled_planners_v1 (conversation_id, timeline, format_version)
             VALUES (?1, ?2, ?3)",
            rusqlite::params![id, demo.timeline(), CANCELLED_FORMAT_VERSION],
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
                "SELECT c.timeline, h.events, c.format_version
                 FROM cancelled_planners_v1 c
                 LEFT JOIN planner_history_v1 h USING (conversation_id)
                 WHERE c.conversation_id = ?1",
                [id],
                |row| {
                    let timeline: String = row.get(0)?;
                    let encoded: Option<String> = row.get(1)?;
                    let version: Option<i64> = row.get(2)?;
                    let events = match (version, encoded) {
                        (None, None) => None,
                        (None, Some(text)) => Some(history::decode(&text)?),
                        (Some(CANCELLED_FORMAT_VERSION), Some(text)) => {
                            Some(history::decode(&text)?)
                        }
                        (Some(CANCELLED_FORMAT_VERSION), None) => {
                            return Err(rusqlite::Error::FromSqlConversionFailure(
                                1,
                                rusqlite::types::Type::Null,
                                "cancellation snapshot is missing its history".into(),
                            ));
                        }
                        (Some(_), _) => {
                            return Err(rusqlite::Error::FromSqlConversionFailure(
                                2,
                                rusqlite::types::Type::Integer,
                                "unsupported cancellation snapshot version".into(),
                            ));
                        }
                    };
                    Ok(CancelledTranscript { timeline, events })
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
        archive.0.execute(
            "INSERT INTO cancelled_planners_v1 (conversation_id, timeline) VALUES (1, 'legacy')",
            [],
        )?;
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

    #[test]
    fn versioned_cancellation_requires_its_history() -> Result<()> {
        let archive = Archive::open(":memory:")?;
        let mut demo = Demo::start(0).unwrap();
        demo.planner_event(Event::Cancel).unwrap();
        demo.planner_event(Event::ConfirmCancelled).unwrap();
        assert!(archive.save_cancelled(1, &demo)?);
        let version: Option<i64> = archive.0.query_row(
            "SELECT format_version FROM cancelled_planners_v1 WHERE conversation_id = 1",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(version, Some(1));
        archive.0.execute(
            "DELETE FROM planner_history_v1 WHERE conversation_id = 1",
            [],
        )?;
        assert!(archive.load(1).is_err());
        archive.0.execute(
            "INSERT INTO cancelled_planners_v1 (conversation_id, timeline) VALUES (2, 'legacy')",
            [],
        )?;
        assert_eq!(archive.load(2)?.unwrap().events, None);
        archive.0.execute(
            "UPDATE cancelled_planners_v1 SET format_version = 99 WHERE conversation_id = 2",
            [],
        )?;
        assert!(archive.load(2).is_err());
        Ok(())
    }

    #[test]
    fn failed_schema_upgrade_preserves_the_old_database() -> Result<()> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE cancelled_planners_v1 (conversation_id INTEGER PRIMARY KEY, timeline TEXT NOT NULL) STRICT;
             INSERT INTO cancelled_planners_v1 VALUES (1, 'legacy');
             CREATE VIEW reviews_v1 AS SELECT 1 AS conversation_id;"
        )?;
        // The view prevents creation of the review table's BEFORE INSERT trigger.
        assert!(Archive::initialize(&mut db).is_err());
        let columns: i64 = db.query_row(
            "SELECT count(*) FROM pragma_table_info('cancelled_planners_v1')",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(columns, 2);
        db.execute_batch("DROP VIEW reviews_v1")?;
        Archive::initialize(&mut db)?;
        assert_eq!(Archive(db).load(1)?.unwrap().timeline, "legacy");
        Ok(())
    }

    #[test]
    fn opens_legacy_schema_and_migrates_new_records() -> Result<()> {
        let path = std::env::temp_dir().join(format!(
            "zoro-legacy-{}-{}.sqlite",
            std::process::id(),
            std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos()
        ));
        {
            let db = Connection::open(&path)?;
            db.execute_batch(
                "CREATE TABLE cancelled_planners_v1 (
                    conversation_id INTEGER PRIMARY KEY,
                    timeline TEXT NOT NULL
                ) STRICT;
                CREATE TABLE planner_history_v1 (
                    conversation_id INTEGER PRIMARY KEY REFERENCES cancelled_planners_v1,
                    events TEXT NOT NULL
                ) STRICT;",
            )?;
            db.execute(
                "INSERT INTO cancelled_planners_v1 VALUES (1, 'text only')",
                [],
            )?;
            db.execute(
                "INSERT INTO cancelled_planners_v1 VALUES (2, 'with events')",
                [],
            )?;
            db.execute(
                "INSERT INTO planner_history_v1 VALUES (2, 'enqueue\nstart\ncancel\ncancelled')",
                [],
            )?;
        }
        let archive = Archive::open(&path)?;
        assert_eq!(archive.load(1)?.unwrap().events, None);
        assert_eq!(
            archive.load(2)?.unwrap().events.unwrap(),
            vec![
                Event::Enqueue,
                Event::Start,
                Event::Cancel,
                Event::ConfirmCancelled
            ]
        );
        let mut demo = Demo::start(1).unwrap();
        demo.advance().unwrap();
        demo.planner_event(Event::Cancel).unwrap();
        demo.planner_event(Event::ConfirmCancelled).unwrap();
        assert!(archive.save_cancelled(3, &demo)?);
        archive.0.execute(
            "DELETE FROM planner_history_v1 WHERE conversation_id = 3",
            [],
        )?;
        assert!(archive.load(3).is_err());
        assert!(archive.save_cancelled(4, &demo)?);
        drop(archive);
        let reopened = Archive::open(&path)?;
        assert_eq!(reopened.load(1)?.unwrap().events, None);
        assert_eq!(reopened.load(2)?.unwrap().events.unwrap().len(), 4);
        assert!(reopened.load(3).is_err());
        assert_eq!(
            reopened.load(4)?.unwrap().events.as_deref(),
            Some(demo.planner_history())
        );
        drop(reopened);
        std::fs::remove_file(path).unwrap();
        Ok(())
    }
}
