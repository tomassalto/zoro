// SPDX-License-Identifier: MPL-2.0
//! Pure selection over trusted coordinator metadata for one offline turn.
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipient {
    Planner,
    Reviewer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    pub project: u64,
    pub task: u64,
}

/// One logical source retains its ID across revisions, including revocations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item<'a> {
    pub scope: Scope,
    pub source: u64,
    pub revision: u64,
    pub recipients: &'a [Recipient],
    pub text: &'a str,
}

/// The coordinator supplies mandatory source IDs in prompt order.
/// Each ID represents one objective, pin, correction or handoff.
pub struct Turn<'a> {
    pub scope: Scope,
    pub recipient: Recipient,
    pub required: &'a [u64],
    pub limit: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Blocked {
    NoRequiredSources,
    ConflictingRevision(u64),
    Unavailable(u64),
    OverBudget { required: usize, limit: usize },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Packet {
    pub text: String,
    /// Source and revision in transmission order.
    pub included: Vec<(u64, u64)>,
    /// Only eligible optional items can appear in this local report.
    pub skipped_for_size: Vec<u64>,
}

impl Packet {
    fn append(&mut self, item: &Item<'_>) {
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.text.push_str(item.text);
        self.included.push((item.source, item.revision));
    }
}

/// Input order is oldest to newest. Resolve revisions before checking access
/// so a withdrawn item cannot fall back to an older, shareable revision.
pub fn select(turn: &Turn<'_>, history: &[Item<'_>]) -> Result<Packet, Blocked> {
    select_with_base(turn, history, "")
}

pub(crate) fn select_with_base(
    turn: &Turn<'_>,
    history: &[Item<'_>],
    base: &str,
) -> Result<Packet, Blocked> {
    if base.is_empty() && turn.required.is_empty() {
        return Err(Blocked::NoRequiredSources);
    }
    let mut latest: BTreeMap<u64, (usize, &Item<'_>, bool)> = BTreeMap::new();
    for (index, item) in history
        .iter()
        .enumerate()
        .filter(|(_, i)| i.scope == turn.scope)
    {
        let entry = latest.entry(item.source).or_insert((index, item, false));
        if item.revision > entry.1.revision {
            *entry = (index, item, false);
        } else if item.revision == entry.1.revision && item != entry.1 {
            entry.2 = true;
        }
    }
    let mut packet = Packet {
        text: base.to_owned(),
        included: vec![],
        skipped_for_size: vec![],
    };
    let allowed =
        |item: &Item<'_>| item.recipients.contains(&turn.recipient) && !item.text.trim().is_empty();
    let mut seen = std::collections::BTreeSet::new();
    let mut required = base.len();
    for &id in turn.required {
        if !seen.insert(id) {
            continue;
        }
        let (_, item, conflict) = latest.remove(&id).ok_or(Blocked::Unavailable(id))?;
        if conflict {
            return Err(Blocked::ConflictingRevision(id));
        }
        if !allowed(item) {
            return Err(Blocked::Unavailable(id));
        }
        required = required
            .saturating_add(usize::from(required > 0))
            .saturating_add(item.text.len());
        if required <= turn.limit {
            packet.append(item);
        }
    }
    if required > turn.limit {
        return Err(Blocked::OverBudget {
            required,
            limit: turn.limit,
        });
    }
    let mut optional: Vec<_> = latest
        .into_values()
        .filter(|(_, item, conflict)| !conflict && allowed(item))
        .collect();
    optional.sort_unstable_by_key(|(index, _, _)| std::cmp::Reverse(*index));
    for (_, item, _) in optional {
        // Every optional message needs one additional newline.
        if item.text.len() < turn.limit - packet.text.len() {
            packet.append(item);
        } else {
            packet.skipped_for_size.push(item.source);
        }
    }
    Ok(packet)
}
