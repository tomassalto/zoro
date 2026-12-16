-- SPDX-License-Identifier: MPL-2.0
CREATE TABLE IF NOT EXISTS reviews_v1 (
    conversation_id INTEGER PRIMARY KEY,
    timeline TEXT NOT NULL,
    planner_input TEXT NOT NULL,
    proposal TEXT NOT NULL,
    reviewer_input TEXT NOT NULL,
    reply TEXT NOT NULL,
    preview TEXT NOT NULL,
    planner_events TEXT NOT NULL,
    reviewer_events TEXT NOT NULL,
    edit_events TEXT NOT NULL
) STRICT;

-- Both snapshot formats share one conversation ID namespace.
CREATE TRIGGER IF NOT EXISTS unique_review_id BEFORE INSERT ON reviews_v1
WHEN EXISTS (SELECT 1 FROM cancelled_planners_v1 WHERE conversation_id = NEW.conversation_id)
BEGIN SELECT RAISE(ABORT, 'conversation already archived'); END;

CREATE TRIGGER IF NOT EXISTS unique_cancelled_id BEFORE INSERT ON cancelled_planners_v1
WHEN EXISTS (SELECT 1 FROM reviews_v1 WHERE conversation_id = NEW.conversation_id)
BEGIN SELECT RAISE(ABORT, 'conversation already archived'); END;
