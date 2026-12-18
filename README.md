# Zoro

## Offline walkthrough

Run `cargo run -p zoro-store --example offline_demo --frozen` from the repository root. The example uses scripted planner and reviewer data, prints the exact reviewer input, records a denied edit and a separately cancelled run, then reopens `target/zoro-offline-demo.sqlite` and checks the archived decisions and events. No AI account, credentials or network connection is needed after Cargo dependencies are available locally. Pass a database path as the first argument after `--` to use a different file. The default is under Cargo's ignored `target` directory.

![Zoro — One workspace. Multiple agents.](assets/brand/banner.png)

Zoro is a Windows desktop project for coordinating coding agents in one conversation. The goal is to let you inspect what each agent receives and decide when it may act.

**Early development · Offline Rust core**

The Rust library models approvals, cancellation and replay. A scripted example passes a proposal between two runs. The desktop demo and live integrations are still planned.

## Try the core

With stable Rust and the native build tools installed, run `cargo fetch --locked` once from the repository root. Then run `cargo test --workspace --frozen` offline. The core uses only the standard library. The storage tests compile bundled SQLite and reopen a temporary database with synthetic data. No provider account or API key is required. See [Contributing](CONTRIBUTING.md) for the full checks.

Run `cargo run -p zoro-core --example handoff --frozen` to inspect the exact input of a simulated reviewer. The example compares UTF-8 byte counts as a private log grows. See [context measurement](docs/architecture/context.md) for scope and limitations.

Run `cargo run -p zoro-core --example approval --frozen` for three scripted decisions. Each uses a fresh conversation. The SQL preview is text only and is never executed.

Run `cargo test --release -p zoro-runtime --test ipc --frozen -- --nocapture` to launch two local simulated planner processes, cancel one and verify that the other finishes. See the [offline process protocol](ARCHITECTURE.md#offline-process-experiment).

## A conversation worth testing

> Ask Devin to propose a fix. Have Codex review it. Stop before changing files.

The proposed first demo runs offline with two scripted agents. You can inspect the reviewer's input, decline a simulated edit and replay the conversation. Real integrations will be evaluated separately.

## Start here

| Question | Document |
| --- | --- |
| What should the first demo do? | [Product brief](PRODUCT.md) |
| How does a shared chat preserve separate sessions? | [Architecture](ARCHITECTURE.md) |
| What evidence would change the plan? | [Roadmap](ROADMAP.md) |
| Which costs and permissions can we control? | [Provider research](docs/research/providers.md) · [Security](SECURITY.md) |
| Why consider GPUI? | [Desktop research](docs/research/desktop.md) |
| How will we measure performance? | [Benchmark protocol](docs/performance/methodology.md) |
| How do we work together? | [Contributing](CONTRIBUTING.md) · [Guía de aprendizaje en español](docs/learning.es.md) |

Zed is an optional editor and a design reference. GPUI is the first candidate for the application's UI. Neither is required to read these documents.

## License

Zoro is licensed under the [Mozilla Public License 2.0](LICENSE).
