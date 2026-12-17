# Candidate architecture

A single Rust desktop application with a headless coordination core. Start with conceptual boundaries. Split Cargo workspace crates only when a test, dependency or reuse case benefits.

| Boundary | Owns | Must remain independent of |
| --- | --- | --- |
| Domain | Tasks, runs, decisions and valid transitions | GUI, storage and provider SDKs |
| Coordination | Turn budgets, routing, approvals and context selection | Window lifetime and transport formats |
| Ports and adapters | Provider capabilities, events and persistence | Visual controls |
| Desktop | Timeline, inspector, input and focus | Raw protocol messages |

The desktop submits commands. The coordinator validates each command, records the transition and emits events. A view can be rebuilt from stored state. Only the coordinator may start a follow-up turn.

## Offline reviewer contract

`Demo` owns a trusted `Box<dyn OfflineReviewer>` until dispatch. Dynamic dispatch lets tests substitute a counting, failing or echo fixture without making the archive generic over provider types. The planner remains scripted. Bind a reviewer before the first planner output or lifecycle change. Both handoff paths validate the input before calling the same adapter.

The adapter borrows the selected text and returns an owned reply or a typed error. Only the coordinator can grant access to the edit workflow. It caches a successful review and treats an unavailable reviewer or blank reply as terminal for this demo. There is no automatic fallback. SQLite stores successful replies after a decision. Failed attempts remain in memory.

This synchronous interface is for trusted offline code. It cannot sandbox Rust implementations, interrupt blocking calls or authenticate remote providers. Live adapters will need session identity, capability checks, bounded event delivery and cancellation before use. Run `cargo test --release --frozen -p zoro-core --test provider` and `cargo test --release --frozen -p zoro-store --test selected`.

## Offline planner concurrency

`zoro-runtime` depends on Tokio and `zoro-core`. Each `PlannerStream` moves a running demo into its own task. Before advancing, the producer [reserves a channel slot](https://docs.rs/tokio/latest/tokio/sync/mpsc/struct.Sender.html#method.reserve). Capacity one bounds unread output to one chunk per task. It does not bound the transcript or task count.

`finish` drains remaining output. `cancel` [closes the receiver](https://docs.rs/tokio/latest/tokio/sync/mpsc/struct.Receiver.html#method.close) and waits for the worker to return the demo. An unread chunk can remain in the transcript. Completion wins if the worker already finished. Dropping a stream closes the channel without waiting for acknowledgement.

This covers cooperative offline work only. No external process or remote job is stopped. Run `cargo test -p zoro-runtime --release --frozen` for ordering, backpressure and cancellation tests.

## Asynchronous offline review

Planner completion never schedules another turn. The coordinator explicitly moves its demo into `ReviewPool::start` or `ReviewPool::selected`. The latter takes a preview and an immutable snapshot of synthetic source revisions. The core revalidates against that snapshot inside the worker. Changes after submission are invisible to it. Selected edits revalidate the retained review later, but live authorization still requires a separate revocation mechanism beyond this offline snapshot.

The trusted reviewer remains synchronous. Tokio's [blocking pool](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html) keeps a slow call off the async executor. Awaiting `finish` returns the demo and either an owned reply or a handoff error. Worker failure is a separate join error. Reusing the demo retains the core's single-dispatch rule.

Share one pool across conversations by cloning it. Each pool owns a separate semaphore. Admission takes one permit immediately or returns `Busy` with the original demo. There is no implicit queue or retry. Refresh any selected context before resubmitting.

The deadline starts on admission and covers queue time, work and result retrieval. Use a Tokio runtime with timers enabled. A timeout discards the demo and any late reply. The blocking worker owns its permit until it exits, even after the caller times out. Dropping the handle attempts to abort queued work. A running synchronous call cannot be interrupted and may outlive its waiter. Explicit `discard` waits for termination without a deadline. This is suitable only for finite, trusted fixtures. A permanently blocked worker would permanently consume a slot.

Selected edits bind a completed review to compact provenance: scope, required IDs and included source revisions. `Demo::request_edit_selected` and approving with `Demo::decide_selected` recompute the reviewer packet from the current borrowed history and required IDs, comparing text and provenance before changing the edit run. Revocation or any included change blocks approval; denial and cancellation stay available for a legitimate pending request. Legacy edit methods require context for selected sessions, and retries with identical text from other sources do not reopen or reassign a review. The core cannot observe a coordinator that withholds a revocation from the borrow it supplies.

Run `cargo test -p zoro-runtime --test review --frozen` for cancellation, stale previews, saturation, timeout, recovery and isolation between two conversations. Run `cargo test -p zoro-core --test approval --frozen` for selected edit revocation.

## Offline process experiment

Run `cargo test --release -p zoro-runtime --test ipc --frozen -- --nocapture`. Cargo supplies the absolute path of the trusted `zoro-mock` binary. Two children announce readiness with distinct process IDs. The test cancels one after its first proposal fragment, then checks the other transcript and both exit statuses.

Each child owns a synthetic planner and a dedicated pair of pipes. The parent clears inherited environment variables and passes no arguments, credentials or conversation text. This is not a sandbox. The caller must never accept an executable path from model output.

| Direction | Bytes | Meaning |
| --- | --- | --- |
| Child to parent | `ZORO1` | Protocol version and readiness |
| Parent to child | `N` | Request one fragment |
| Child to parent | `T`, one unsigned length byte, payload | 1–255 UTF-8 bytes |
| Child to parent | `D` | Completed |
| Parent to child | `C` | Cancel between fragments |
| Child to parent | `X` | Cancellation acknowledged |

Each handshake or command defaults to a five-second deadline. Terminal frames require EOF and successful exit. Dropping an exchange invalidates the pipe without confirming exit. Only direct children are tracked outside Windows.

On Windows, the parent assigns each trusted fixture to two anonymous [nested jobs](https://learn.microsoft.com/en-us/windows/win32/procthread/nested-jobs) by process handle before sending commands. The outer job measures CPU and counts active members. Closing the inner kill-on-close job stops remaining members. Assignment failure rejects startup. Assignment happens after spawn, so this requires a trusted child that waits for a command before creating descendants. It is not an isolation boundary for arbitrary programs.

The Windows-only fault command `S` starts a bounded idle descendant and replies `S` before blocking. Explicit `stop_group` records acknowledgement separately from timeout, closes the inner job, waits for the direct child and requires zero active outer members within five seconds. Timeout is a failure if cleanup cannot be verified. Dropping the handle alone offers no verification. See the [measurement procedure](docs/performance/methodology.md#windows-process-benchmark).

On Windows, each in-flight pipe operation holds the kill-on-close handle alongside the direct child. An interrupted operation drops both even when the caller retains the agent. Only a successful nonterminal response restores them. The outer job remains available through `active_processes()` to observe cleanup. Closing a handle requests termination. Only an observed zero count confirms that no group members remain.

## A review turn

1. Resolve the conversation, active task, recipient session and remaining turn budget.
2. Build a [context packet](docs/architecture/context.md) and check the destination and sharing policy.
3. Send it through the chosen adapter. Associate each event with the run, turn and provider session.
4. Coalesce display updates under load. Preserve ordered text and never drop authorization or terminal events. Bound queues and slow producers or fail visibly when limits are reached.
5. Persist the outcome before scheduling any handoff. On restart, reconcile interrupted work with the provider or mark it unknown. Never resend a potentially executed action blindly.

## State and failure handling

The offline [run model](crates/zoro-core/src/run.rs) accepts ordered events for one run. A rejected event changes neither state nor history. Approval IDs are single-use within that run. Denial ends the run as `Failed` with a distinct `Deny` event. Replaying the log checks the same rules without side effects.

The coordinator must eventually bind each decision to a verified human, operation, scope and cost policy. A matching numeric ID alone cannot authorize a real tool. Unknown remote outcomes and process supervision are outside this first model.

Queued runs can start or be cancelled. Running turns may wait for a human, finish, fail or enter cancellation. A denial stops the proposed action. Cancelling is pending until termination is confirmed. Loss of contact leaves an unknown outcome. Late events never reopen terminal runs.

Keep the GUI event loop responsive. Evaluate Tokio for subprocess I/O and a dedicated SQLite writer for batched transactions and paged history. WAL permits concurrent readers with one writer. Measure checkpoint cost and recovery. Dropping a Tokio child handle alone can leave a process running.

References include [Cargo workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html), [Tokio process lifecycle](https://docs.rs/tokio/latest/tokio/process/index.html), [SQLite WAL](https://www.sqlite.org/wal.html) and [Windows Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects).

## Reviewed conversations

After a final decision, `Archive::save_review` writes one immutable snapshot of the scripted exchange in one SQLite statement. The two archive formats share conversation IDs. The snapshot keeps each participant's input separate from the local display text, which includes synthetic private logs. Read the stored reviewer input to audit disclosure. Never forward the timeline as context.

`Archive::load_review` validates the three run histories and derives the decision from the edit events. A generic failure cannot stand in for denial. It also requires the display timeline to end with the edit section rebuilt from the stored preview and that validated outcome; a contradictory or ambiguous snapshot fails to load. Decision-like text in planner or reviewer messages is never parsed as state. The result has no live request handle. Text is plaintext and unauthenticated, and this consistency check is not cryptographic authentication. Use synthetic data only. The single-row format fits one bounded exchange and does not support paging or recovering a pending request.

Run `cargo test -p zoro-store --release --frozen review::tests` to verify the round trip, incomplete decisions, ID collisions and invalid approvals.

## Cancelled history experiment

`zoro-store` depends on `zoro-core` and bundled SQLite through rusqlite. Bundling keeps the demo independent of a system SQLite installation at the cost of a native build. Only confirmed planner cancellations can be archived. A transaction stores the synthetic transcript and ordered lifecycle events under a caller-supplied ID. A duplicate fails without replacing history.

On read, the core replays lifecycle events without dispatching work. Invalid transitions and histories that do not end in confirmed cancellation fail to load. The caller receives plain text and event data without a live agent or permission token. New cancellation records carry an explicit format version, and a versioned record without its history fails to load. Opening a database created before versioning adds a nullable version column in place without rewriting stored text or inventing events. Existing rows stay unversioned and remain readable with or without history: an unversioned row with no history is treated as a legacy text-only snapshot because the format cannot distinguish older data from a deleted event row. Unknown versions fail to load. Stream chunks are not replayed individually. The experiment uses plaintext synthetic data only and does not cover process crashes or paging.
