// SPDX-License-Identifier: MPL-2.0
use super::{Archive, Demo, Event, State, history};
use rusqlite::{Error, OptionalExtension, Result, params, types::Type};

#[cfg(test)]
mod tests;

/// Historical result only. No request handle can be reconstructed from this value.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    ApprovedInMemory,
    Denied,
    Cancelled,
}

fn outcome(events: &[Event]) -> Option<Outcome> {
    use Event::*;
    match events {
        [Enqueue, Start, Request(id), Approve(answer), Complete] if id == answer => {
            Some(Outcome::ApprovedInMemory)
        }
        [Enqueue, Start, Request(id), Deny(answer)] if id == answer => Some(Outcome::Denied),
        [Enqueue, Start, Request(_), Cancel, ConfirmCancelled] => Some(Outcome::Cancelled),
        _ => None,
    }
}

fn decision_text(outcome: &Outcome) -> &'static str {
    match outcome {
        Outcome::ApprovedInMemory => "Approved in memory only",
        Outcome::Denied => "Denied",
        Outcome::Cancelled => "Cancelled",
    }
}

fn invalid(column: usize, message: &str) -> Error {
    Error::FromSqlConversionFailure(column, Type::Text, message.into())
}

/// `outcome` is derived from validated edit events. Loading rejects a timeline
/// whose edit section contradicts that outcome.
#[derive(Debug, PartialEq, Eq)]
pub struct ArchivedReview {
    pub timeline: String,
    pub planner_input: String,
    pub proposal: String,
    pub reviewer_input: String,
    pub reply: String,
    pub preview: String,
    pub planner_events: Vec<Event>,
    pub reviewer_events: Vec<Event>,
    pub edit_events: Vec<Event>,
    pub outcome: Outcome,
}

impl Archive {
    /// One atomic insert. Incomplete exchanges are never recorded as decisions.
    pub fn save_review(&self, id: i64, demo: &Demo) -> Result<bool> {
        let Some(exchange) = demo.exchange() else {
            return Ok(false);
        };
        if outcome(demo.edit_history()).is_none() {
            return Ok(false);
        }
        self.0.execute(
            "INSERT INTO reviews_v1 (conversation_id, timeline, planner_input, proposal,
             reviewer_input, reply, preview, planner_events, reviewer_events, edit_events)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                demo.timeline(),
                exchange.planner_input,
                exchange.proposal,
                exchange.review.input,
                exchange.review.reply,
                exchange.preview,
                history::encode(demo.planner_history()),
                history::encode(exchange.review.run.history()),
                history::encode(demo.edit_history())
            ],
        )?;
        Ok(true)
    }

    pub fn load_review(&self, id: i64) -> Result<Option<ArchivedReview>> {
        self.0
            .query_row(
                "SELECT timeline, planner_input, proposal, reviewer_input, reply, preview,
                 planner_events, reviewer_events, edit_events FROM reviews_v1
                 WHERE conversation_id = ?1",
                [id],
                |row| {
                    let timeline: String = row.get(0)?;
                    let preview: String = row.get(5)?;
                    let events = |index: usize, states: &[State]| {
                        history::decode_run(&row.get::<_, String>(index)?, index, states)
                    };
                    let edit_events =
                        events(8, &[State::Completed, State::Failed, State::Cancelled])?;
                    let outcome =
                        outcome(&edit_events).ok_or_else(|| invalid(8, "invalid edit decision"))?;
                    // Rebuild the expected suffix from stored fields; never parse agent text as state.
                    let expected =
                        format!("\nSimulated edit: {preview}\n{}", decision_text(&outcome));
                    if !timeline.ends_with(&expected) {
                        return Err(invalid(0, "timeline contradicts the validated decision"));
                    }
                    Ok(ArchivedReview {
                        timeline,
                        planner_input: row.get(1)?,
                        proposal: row.get(2)?,
                        reviewer_input: row.get(3)?,
                        reply: row.get(4)?,
                        preview,
                        planner_events: events(6, &[State::Completed])?,
                        reviewer_events: events(7, &[State::Completed])?,
                        edit_events,
                        outcome,
                    })
                },
            )
            .optional()
    }
}
