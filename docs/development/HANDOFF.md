# Handoff between sessions

## Worked example · offline review

- **Goal** — Let a second scripted agent review a proposal without receiving private test output.
- **Boundary** — [PR #3](https://github.com/tomassalto/zoro/pull/3), branch `feat/offline-handoff`, revision `a820673`. Compare against the actual head before resuming.
- **Read first** — On that revision, inspect `crates/zoro-core/src/offline.rs`, `tests/offline.rs` and `examples/handoff.rs` within the crate.
- **Evidence** — The local fixture at that revision produced a 186-byte packet even with 10,000 synthetic private lines. Eleven tests passed locally. The measurement covers UTF-8 payload size only.
- **Next check** — Cancel between two proposal chunks. No late chunk may be appended and no review may start. Preserve the pinned constraint on successful completion.
- **Limits** — Offline fixtures only. No provider credentials, live model calls, persistent data or automatic merge.

## Reusable format

Copy the following into the task's PR or a new session. Include only approved, relevant content. Link to source revisions instead of copying raw logs. Identify decisions superseded by the owner. Never include private chat history, tokens or credentials.

```text
Goal and acceptance criterion
Branch, base, exact revision and any uncommitted work
Relevant paths and smallest reproduction
Decisions and constraints still in effect
Checks run, results, skipped checks and uncertainties
Next action and actions requiring fresh consent
```
