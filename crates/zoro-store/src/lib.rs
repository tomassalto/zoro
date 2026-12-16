// SPDX-License-Identifier: MPL-2.0
//! Read-only snapshots of cancelled, synthetic planner conversations.
#![forbid(unsafe_code)]

use rusqlite::{Connection, OptionalExtension, Result};
use std::path::Path;
use zoro_core::{State, offline::Demo};

pub struct Archive(Connection);

/// A transcript has no live agent, permission token or resume operation.
#[derive(Debug, PartialEq, Eq)]
pub struct CancelledTranscript {
    pub timeline: String,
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
        Ok(Self(db))
    }

    /// Return false until cancellation is confirmed. Duplicate IDs fail
    /// instead of replacing an existing conversation.
    pub fn save_cancelled(&self, id: i64, demo: &Demo) -> Result<bool> {
        if demo.planner_state() != State::Cancelled {
            return Ok(false);
        }
        self.0.execute(
            "INSERT INTO cancelled_planners_v1 VALUES (?1, ?2)",
            rusqlite::params![id, demo.timeline()],
        )?;
        Ok(true)
    }

    pub fn load(&self, id: i64) -> Result<Option<CancelledTranscript>> {
        self.0
            .query_row(
                "SELECT timeline FROM cancelled_planners_v1 WHERE conversation_id = ?1",
                [id],
                |row| {
                    Ok(CancelledTranscript {
                        timeline: row.get(0)?,
                    })
                },
            )
            .optional()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zoro_core::Event;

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
        assert_eq!(reopened.load(3)?, None);
        drop(reopened);
        std::fs::remove_file(path).unwrap();
        Ok(())
    }
}
