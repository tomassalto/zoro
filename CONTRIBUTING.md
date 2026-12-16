# Contributing

The current milestone is design review. No build commands or CI jobs exist yet. Keep public documentation in English and label proposals, evidence and measurements separately.

## Reviewable changes

Start a short-lived branch from a clean `main`. Use a descriptive name such as `docs/context-policy` or `feat/offline-review`. Stage only the files or hunks that belong together. Read `git diff --cached` before committing and run `git diff --cached --check` to catch whitespace issues.

Use a concise subject such as `docs: clarify review handoffs`. Once a remote exists, open a pull request against `main` with the motivation, verification evidence and remaining risks. Do not include credentials, local conversations or account details.

Describe the user-visible behavior, one failure case and how a reviewer can verify both. Keep unrelated refactors separate. Explain alternatives for changes to provider contracts, permissions or stored history. Use synthetic data in examples.

## Future Rust quality checks

Once a Cargo workspace exists, plan Windows CI for formatting, Clippy, workspace tests and a clean build. Run deterministic provider contracts without credentials. Include denial, duplicate events, malformed output, cancellation, crash recovery and migration fixtures. Keep paid integration tests opt-in and isolated from contributor builds.

Record manual accessibility checks and benchmark environment details separately. A passing unit suite cannot establish screen reader usability or performance on target hardware.
