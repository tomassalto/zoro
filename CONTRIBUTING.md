# Contributing

The current milestone is the offline core. Keep public documentation in English and label proposals, evidence and measurements separately.

## Reviewable changes

Start with the [current baseline](docs/development/CURRENT-STATE.md). Use the [handoff format](docs/development/HANDOFF.md) for work in progress and the [backlog](docs/development/BACKLOG.md) for sequencing.

Start a short-lived branch from a clean `main`. Use a descriptive name such as `docs/context-policy` or `feat/offline-review`. Stage only the files or hunks that belong together. Read `git diff --cached` before committing and run `git diff --cached --check` to catch whitespace issues.

Use one branch per independently reviewable outcome. Keep related additions, removals, tests and documentation together. Split unrelated fixes when they can ship or be reverted separately. Use `feat/`, `fix/`, `docs/`, `refactor/` or `ci/` to describe intent. For parallel work, assign each branch one writer and give each agent a separate checkout. Review against a specific commit. After checks and human approval, prefer a squash merge and retire the merged branch.

Use a concise subject such as `docs: clarify review handoffs`. Once a remote exists, open a pull request against `main` with the motivation, verification evidence and remaining risks. Do not include credentials, local conversations or account details.

Describe the user-visible behavior, one failure case and how a reviewer can verify both. Keep unrelated refactors separate. Explain alternatives for changes to provider contracts, permissions or stored history. Use synthetic data in examples.

## Local Rust checks

Install stable Rust with rustfmt and Clippy. On Windows use the MSVC toolchain with Visual Studio C++ Build Tools and the Windows SDK. Run from the workspace root:

```sh
cargo fetch --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --frozen -- -D warnings
cargo test --workspace --frozen
cargo build --workspace --release --frozen
```

The [Windows workflow](.github/workflows/rust.yml) runs these checks on pull requests targeting `main` and pushes to `main`. Cargo runs with a frozen lockfile and offline dependency resolution. When adding external dependencies, prepare them with a locked fetch before running the frozen checks.

As adapters and storage arrive, add deterministic provider contracts, malformed output, crash recovery and migration fixtures. Keep paid integration tests opt-in and isolated from contributor builds.

Record manual accessibility checks and benchmark environment details separately. A passing unit suite cannot establish screen reader usability or performance on target hardware.

## Windows application control

If Cargo reports OS error 4551 before a test starts, match its timestamp and executable path with event 3077 in Event Viewer under Microsoft → Windows → CodeIntegrity → Operational. Check the policy name in the event details. A compiler error loading a procedural macro can also be related if there is a matching DLL event. A compiler error alone is insufficient evidence.

Record the affected target and profile as blocked. Verify the revision in Windows CI and report local checks separately. Keep protections enabled and remove private paths from shared reports. See [Microsoft Smart App Control](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/smart-app-control).
