# Security design requirements

These are proposed controls. There is no released software or active vulnerability reporting channel yet.

- Treat model output, Markdown, tool results and agent messages as untrusted data. Disable remote content and automatic link activation in the offline demo.
- Keep credentials out of transcripts, repositories, fixtures and SQLite. Prefer provider-managed sign-in. Redact diagnostic exports and preview outgoing content.
- Bind consent to the agent, workspace, run, operation, arguments and target revision. Invalidate it on cancellation, timeout or any change. Reject replay and duplicate approvals.
- Deny a requested mode if the provider cannot enforce a required restriction. A prompt instruction alone cannot enforce filesystem or network isolation.
- Keep simulation in memory except for explicitly local demo history. Never invoke a real tool from a fixture.
- Distinguish a cancelled conversation turn from a stopped local process or remote job. Verify termination before claiming cleanup. Never terminate unrelated processes.
- Before public release, document retention and deletion, review dependency licenses and establish a private reporting channel. Never post secrets or private transcripts in public issues.
