// SPDX-License-Identifier: MPL-2.0
//! Offline comparison. All raw baselines are deliberately confined to this fixture.
use std::{collections::HashMap, hint::black_box, time::Instant};
use zoro_core::context::{Item, Recipient::Reviewer, Scope, Turn, select};

const SCOPE: Scope = Scope {
    project: 1,
    task: 42,
};
const LIMIT: usize = 256;
const WINDOW: usize = 8;
const REQUIRED: [&str; 4] = [
    "Goal: prevent duplicate records",
    "Pinned: preserve the public API",
    "Decision: SQLite",
    "Correction: handle concurrent inserts",
];
const STALE: &str = "Decision: PostgreSQL";
const PRIVATE: &str = "Private: synthetic trace";

fn fixture(size: usize) -> Vec<Item<'static>> {
    let item = |source, text| Item {
        scope: SCOPE,
        source,
        revision: 1,
        recipients: &[Reviewer],
        text,
    };
    let mut history = vec![item(1, REQUIRED[0]), item(2, REQUIRED[1]), item(3, STALE)];
    for i in 0..size - 6 {
        history.push(item(i as u64 + 10, "Note: synthetic progress"));
    }
    history.push(Item {
        revision: 2,
        ..item(3, REQUIRED[2])
    });
    history.push(Item {
        recipients: &[],
        ..item(5, PRIVATE)
    });
    history.push(item(4, REQUIRED[3]));
    history
}

fn join(items: &[Item<'_>]) -> String {
    let mut text = String::new();
    for item in items {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(item.text);
    }
    text
}

// Same scope and recipient throughout this fixture. Revisions strictly increase.
fn authorized_recent(items: &[Item<'_>]) -> String {
    let mut latest = HashMap::new();
    for item in items {
        latest.insert(item.source, item.revision);
    }
    let mut window: Vec<_> = items
        .iter()
        .rev()
        .filter(|i| latest[&i.source] == i.revision && i.recipients.contains(&Reviewer))
        .take(WINDOW)
        .copied()
        .collect();
    window.reverse();
    join(&window)
}

const STRATEGIES: [&str; 4] = ["full", "last8", "authorized8", "zoro"];

fn build(strategy: usize, history: &[Item<'_>]) -> String {
    match strategy {
        0 => join(history),
        1 => join(&history[history.len().saturating_sub(WINDOW)..]),
        2 => authorized_recent(history),
        3 => {
            select(
                &Turn {
                    scope: SCOPE,
                    recipient: Reviewer,
                    required: &[1, 2, 3, 4],
                    limit: LIMIT,
                },
                history,
            )
            .unwrap()
            .text
        }
        _ => unreachable!(),
    }
}

fn facts(text: &str) -> usize {
    REQUIRED
        .iter()
        .filter(|fact| text.lines().any(|line| line == **fact))
        .count()
}

fn main() {
    println!("messages,strategy,sample,ns,bytes,required,stale,private,overflow");
    for size in [1000, 10000, 100000] {
        let history = fixture(size);
        for round in 0..36 {
            for offset in 0..STRATEGIES.len() {
                let index = (round + offset) % STRATEGIES.len();
                let start = Instant::now();
                let text = black_box(build(index, black_box(&history)));
                let ns = start.elapsed().as_nanos();
                if round >= 4 {
                    println!(
                        "{size},{},{},{ns},{},{},{},{},{}",
                        STRATEGIES[index],
                        round - 3,
                        text.len(),
                        facts(&text),
                        text.contains(STALE),
                        text.contains(PRIVATE),
                        text.len() > LIMIT
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixture_exercises_privacy_recency_and_budget() {
        for size in [1000, 10000, 100000] {
            let history = fixture(size);
            assert_eq!(history.len(), size);
            for (i, expected) in [
                (0, (4, true, true, true)),
                (1, (2, false, true, false)),
                (2, (2, false, false, false)),
                (3, (4, false, false, false)),
            ] {
                let text = build(i, &history);
                assert_eq!(
                    (
                        facts(&text),
                        text.contains(STALE),
                        text.contains(PRIVATE),
                        text.len() > LIMIT
                    ),
                    expected
                );
            }
        }
    }
}
