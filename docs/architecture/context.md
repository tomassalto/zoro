# One timeline, independent sessions

A conversation is the human-readable record. A task defines the objective. A provider session may retain private history. A context packet is the content Zoro chooses to send for one turn. The inspector can verify the packet. Provider-internal prompts, caches and summaries may remain invisible.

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

### Planned comparison

Replay identical synthetic conversations against full history, a recent-message window and task-based selection. Include a late correction, superseded decision, unrelated private log and an old pinned rule. Compare outbound bytes, known token counts, selection latency, required facts preserved and forbidden disclosures. Reject any strategy that leaks private data. Report overflow as a failure to fit. Fixture recall alone cannot prove model answer quality.
