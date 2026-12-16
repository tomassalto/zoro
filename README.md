# Zoro

![Zoro — One workspace. Multiple agents.](assets/brand/banner.png)

Zoro is a Windows desktop project for coordinating coding agents in one conversation. The goal is to let you inspect what each agent receives and decide when it may act.

**Early development · Offline Rust core**

The first Rust library models one agent run, including approvals, cancellation and replay. The desktop demo, provider integrations and benchmarks are still planned.

## Try the core

With stable Rust and the native build tools installed, run `cargo test --workspace --frozen` from the repository root. The tests use the standard library and require no provider account or API key. See [Contributing](CONTRIBUTING.md) for the full checks.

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
