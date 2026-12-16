// SPDX-License-Identifier: MPL-2.0
//! Stable v1 tags independent of Rust enum names and discriminants.
use super::{Event, Run, State};
use rusqlite::{Error, Result};

pub fn encode(events: &[Event]) -> String {
    events
        .iter()
        .map(|event| match event {
            Event::Enqueue => "enqueue".into(),
            Event::Start => "start".into(),
            Event::Request(id) => format!("request:{id}"),
            Event::Approve(id) => format!("approve:{id}"),
            Event::Deny(id) => format!("deny:{id}"),
            Event::Cancel => "cancel".into(),
            Event::ConfirmCancelled => "cancelled".into(),
            Event::Complete => "complete".into(),
            Event::Fail => "fail".into(),
        })
        .collect::<Vec<String>>()
        .join("\n")
}

pub fn decode(text: &str) -> Result<Vec<Event>> {
    let invalid = || {
        Error::FromSqlConversionFailure(
            1,
            rusqlite::types::Type::Text,
            "invalid cancelled planner history".into(),
        )
    };
    let mut events = Vec::new();
    for tag in text.split('\n') {
        events.push(match tag {
            "enqueue" => Event::Enqueue,
            "start" => Event::Start,
            "cancel" => Event::Cancel,
            "cancelled" => Event::ConfirmCancelled,
            "complete" => Event::Complete,
            "fail" => Event::Fail,
            _ => {
                let (kind, value) = tag.split_once(':').ok_or_else(invalid)?;
                let id = value.parse().map_err(|_| invalid())?;
                match kind {
                    "request" => Event::Request(id),
                    "approve" => Event::Approve(id),
                    "deny" => Event::Deny(id),
                    _ => return Err(invalid()),
                }
            }
        });
    }
    let run = Run::replay(&events).map_err(|_| invalid())?;
    if run.state() != State::Cancelled || !events.starts_with(&[Event::Enqueue, Event::Start]) {
        return Err(invalid());
    }
    Ok(events)
}
