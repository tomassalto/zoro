// SPDX-License-Identifier: MPL-2.0
use zoro_core::context::{Blocked, Item, Recipient::*, Scope, Turn, select};

const SCOPE: Scope = Scope {
    project: 1,
    task: 2,
};

fn item(source: u64, text: &str) -> Item<'_> {
    Item {
        scope: SCOPE,
        source,
        revision: 1,
        recipients: &[Reviewer],
        text,
    }
}

fn turn(required: &[u64], limit: usize) -> Turn<'_> {
    Turn {
        scope: SCOPE,
        recipient: Reviewer,
        required,
        limit,
    }
}

#[test]
fn latest_correction_and_old_pin_survive_noise() {
    let mut history = vec![
        item(1, "Goal"),
        item(2, "Keep API"),
        item(3, "Old decision"),
    ];
    history.extend((10..10010).map(|id| Item {
        recipients: &[],
        ..item(id, "private log")
    }));
    history.extend([
        Item {
            revision: 2,
            ..item(3, "New decision")
        },
        Item {
            scope: Scope {
                project: 99,
                ..SCOPE
            },
            revision: 3,
            ..item(3, "foreign")
        },
        Item {
            scope: Scope { task: 99, ..SCOPE },
            ..item(4, "other task")
        },
        Item {
            recipients: &[Planner],
            ..item(5, "planner only")
        },
        item(6, "Evidence"),
    ]);
    let request = turn(&[1, 2, 3, 2], 100);
    let packet = select(&request, &history).unwrap();
    assert_eq!(packet.text, "Goal\nKeep API\nNew decision\nEvidence");
    assert_eq!(packet.included, [(1, 1), (2, 1), (3, 2), (6, 1)]);
    assert_eq!(packet, select(&request, &history).unwrap());
}

#[test]
fn revocation_never_exposes_an_older_revision() {
    let history = [
        item(1, "Goal"),
        Item {
            revision: 2,
            recipients: &[],
            ..item(2, "withdrawn")
        },
        item(2, "old"),
    ];
    assert_eq!(select(&turn(&[1], 100), &history).unwrap().text, "Goal");
    assert_eq!(
        select(&turn(&[1, 2], 100), &history),
        Err(Blocked::Unavailable(2))
    );
}

#[test]
fn optional_messages_are_whole_and_newest_first() {
    let history = [
        item(1, "á"),
        item(2, "a"),
        item(3, "b"),
        item(4, "too long"),
    ];
    let p = select(&turn(&[1], 6), &history).unwrap();
    assert_eq!(p.text, "á\nb\na");
    assert_eq!(p.skipped_for_size, [4]);
    assert_eq!(
        select(&turn(&[1, 2], 3), &history),
        Err(Blocked::OverBudget {
            required: 4,
            limit: 3
        })
    );
}

#[test]
fn duplicate_conflicting_and_missing_sources() {
    let history = [item(1, "Goal"), item(1, "Goal"), item(2, "A"), item(2, "B")];
    assert_eq!(select(&turn(&[1], 100), &history).unwrap().text, "Goal");
    assert_eq!(
        select(&turn(&[2], 100), &history),
        Err(Blocked::ConflictingRevision(2))
    );
    assert_eq!(
        select(&turn(&[3], 100), &history),
        Err(Blocked::Unavailable(3))
    );
    assert_eq!(
        select(&turn(&[], 100), &history),
        Err(Blocked::NoRequiredSources)
    );
}
