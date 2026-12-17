# One timeline, independent sessions

A conversation is the human-readable record. A task defines the objective. A provider session may retain private history. A context packet is the content Zoro chooses to send for one turn. The inspector can verify the packet. Provider-internal prompts, caches and summaries may remain invisible.

## Implemented offline boundary

The handoff example uses `Demo::start_with_limits`. It measures the entire planner request before starting a run. The planner uses 66 of 96 bytes for the objective and pinned rule. The reviewer uses 186 of 256 bytes for that same request plus the proposal, evidence reference and review question. These limits are fixture choices. Spare bytes never transfer between participants.

`Demo::review_input` builds an inspectable packet from those fields only. It cannot read the timeline or trigger a review. Dispatch uses the same builder. The smaller of the configured reviewer limit and the caller's per-turn limit applies even on retries. Setting either to 185 rejects the fixture before review. No truncation, summarization or automatic fallback occurs. The original `Demo::start` remains available for fixtures with only a per-call reviewer limit.

This is a per-turn UTF-8 size check. A live provider may retain additional session state. Future adapters must account for model-specific tokenization, output reservations and provider-reported usage separately.

## Offline selection experiment

Run `cargo test --release -p zoro-core --test selection --frozen`. The standalone Rust selector accepts an oldest-first history and a turn. The coordinator must assign project, task, stable source IDs, increasing revisions, current authorized recipients and the ordered mandatory IDs. Message text cannot set these fields. A correction replaces the same logical source with a higher revision. A withdrawal must remain in the history with an empty recipient list.

First isolate the project and task. Resolve the highest revision per source before checking recipients, so an older grant cannot override revocation. Conflicting copies of the current revision are unusable. A missing, inaccessible, blank or ambiguous required item blocks selection. Required items keep coordinator order. Eligible optional items follow newest first, skipping whole messages that exceed the remaining UTF-8 byte limit including newline separators. Only the text is intended for a recipient. Source revisions and size omissions stay local.

This experiment uses trusted synthetic metadata and does not infer relevance, authority or corrections from prose.

## Selected offline handoff

`Demo::start_selected` binds the project and task and selects planner context before starting. The fixed objective and pin are mandatory. The reviewer independently receives the baseline request, proposal and review instructions plus eligible items. Each extra item costs one newline and its UTF-8 bytes. The coordinator must supply complete current revisions, grants and required IDs on each call. The fixture cannot detect a caller withholding a revocation.

`preview_selected` returns an opaque `ReviewPreview` bound to one selected demo by a private process-local token, together with the selected scope, the reviewer recipient and a read-only packet. It exposes the scope, recipient and packet, but not the token. The token provides identity within the process, not authentication. `handoff_selected` recomputes the current preview and compares token identity, scope, recipient and packet before dispatch. A preview from another selected demo is rejected with `HandoffError::PreviewChanged` even when scope and text match, without consuming the reviewer. A local retry returns the cached review, and a changed packet requires a fresh preview. `ReviewPool::selected` accepts this preview across the worker boundary. Plain handoff is disabled for selected sessions. SQLite archives both actual inputs after a terminal edit decision. It does not persist the selection report or restore permission to act.

A successful selected review records compact, immutable provenance: the scope, the ordered unique required IDs and the included source/revision pairs. It does not copy message text; the review keeps its own input. `request_edit_selected` and approving through `decide_selected` recompute the reviewer packet from the current borrowed history and coordinator-supplied required IDs, then compare both text and provenance. A revocation, revision change, changed required set or changed included content returns `ApprovalError::ContextChanged` before opening or approving an edit and without mutating edit history. Optional items that stay skipped and messages outside the reviewer's view do not invalidate the review. Denying or cancelling a legitimate pending request remains available because neither executes the edit.

Legacy `request_edit` returns `ApprovalError::ContextRequired` for selected sessions after a review and still returns `ReviewRequired` before any completed review. Legacy approving through `decide` returns `ContextRequired` for a selected pending request. Traditional demos retain their behavior. Retrying `handoff_selected` with identical text from different sources or revisions returns `HandoffError::PreviewChanged` instead of reassigning the existing review, so a restored source needs a fresh review at its new revision.

The core cannot detect a coordinator that omits a revocation from the borrowed history or required IDs. Callers must supply complete current revisions and grants on every request and approval. Provenance stays in memory only.

Run `cargo test -p zoro-core --test approval --frozen` for selected edit revocation, legacy-method behavior, session-bound preview rejection and local single retry. Run `cargo test -p zoro-store --test selected --frozen` for the in-memory SQLite round trip, revoked access and byte boundaries.

## Selection policy to test

1. Filter by project, recipient and consent before ranking. Local access does not imply permission to forward data.
2. Reserve response capacity where the model window is known. Include applicable pinned constraints, current objective and latest human correction first.
3. Add the assigned handoff, source references and recent relevant messages in deterministic order. Deduplicate by stable source and revision.
4. Remove optional logs first. If required content cannot fit, stop and offer a narrower task or fresh session. Never silently discard a constraint.
5. Show inclusion reasons, omitted references and measurement provenance. Label estimates separately from provider reports. Display unknown when the provider exposes no reliable figure.

A handoff records task ID, objective, accepted decisions, changed artifacts with revisions, checks performed, uncertainties and the next question. A referenced artifact requires a fresh access check before forwarding.

## Comparison experiment

### Baseline fixture

Run `cargo run -p zoro-core --example handoff --frozen`. The local transcript before review contains a fixed 186-byte request, proposal and reference, plus 31 UTF-8 bytes per synthetic log line. The scripted reviewer only receives the selected fields. It cannot resolve the reference. A 256-byte limit rejects an oversized required packet instead of truncating a pinned constraint.

| Private lines | Local bytes | Reviewer bytes |
| ---: | ---: | ---: |
| 0 | 186 | 186 |
| 100 | 3,286 | 186 |
| 1,000 | 31,186 | 186 |
| 10,000 | 310,186 | 186 |

These are fixture measurements. The reply is scripted. This checks exclusion and payload size, not token savings, model behavior, session isolation or costs. In live adapters, keep [Codex usage events](https://developers.openai.com/codex/app-server/) and optional [ACP usage updates](https://agentclientprotocol.com/protocol/prompt-turn) separate from local byte counts.

### Reproduce the comparison

From the workspace root, after `cargo fetch --locked`, run these commands in PowerShell.

```powershell
cargo test --release -p zoro-core --example context_bench --frozen
cargo run --release -p zoro-core --example context_bench --frozen > target/context-samples.csv
```

The deterministic fixture uses 1,000, 10,000 and 100,000 entries. Each starts with the objective, a pin and a superseded decision. Repeated progress updates have distinct source IDs. A revised decision, private trace and human correction close the history. The four required lines are the objective, pin, revised decision and correction. The simulated budget is 256 UTF-8 bytes.

| Strategy | Candidate construction |
| --- | --- |
| full | Concatenate all entries in order, including obsolete and private content. |
| last8 | Concatenate the last eight entries without filtering. |
| authorized8 | Resolve revisions and filter for reviewer access before taking the newest eight. Assumes this fixture's single task and ascending revisions. |
| zoro | Call the core selector with four explicit mandatory IDs and fill remaining space with eligible optional messages. |

Raw candidates never leave the benchmark. Reject any candidate with a private line, obsolete decision, overflow or missing required fact. The selector receives explicit priorities. The window strategies do not. These checks measure literal line retention on one scenario, not general relevance or model quality.

Each size runs four warm-up rounds and 32 measured rounds with rotating order. The timer includes construction of the candidate string and any strategy-specific indexing, filtering and selection metadata. Fixture generation, scoring, CSV output, final string disposal, SQLite and provider calls are excluded. Group by message count and strategy. Sort nanoseconds and average observations 16 and 17 for the median. Use observation 31 for nearest-rank p95. Divide by 1,000,000 for milliseconds. Keep the raw CSV with the [run manifest](../performance/methodology.md#reproduction). CI checks fixture invariants without enforcing machine-dependent timing targets.
