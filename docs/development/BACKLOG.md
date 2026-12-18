# Offline milestone

The reproducible command-line walkthrough is in the [README](../../README.md#offline-walkthrough). It covers one selected handoff, denial, cancellation and SQLite reopening with synthetic data. The keyboard and Narrator checks remain part of the Windows UI gate.

[Issues](https://github.com/tomassalto/zoro/issues) and [pull requests](https://github.com/tomassalto/zoro/pulls) own live status. This list describes dependencies and the evidence required before moving on.

| Increment | Depends on | Evidence |
| --- | --- | --- |
| Run lifecycle | None | Invalid events cannot mutate history. |
| Bounded handoff | Lifecycle | One review after success. Private logs stay local. |
| Scripted streaming | Handoff | Cancellation freezes partial output. Repeating the same steps reproduces the same result. |
| Approval preview | Handoff | Denial and stale consent cannot modify files. |
| Windows UI experiment | Recorded fixture | Keyboard, Narrator, scaling and scroll anchoring checked on the same transcript. |

See the [roadmap](../../ROADMAP.md) for live-provider and distribution gates.
