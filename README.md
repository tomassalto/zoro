# Zoro

![Zoro — One workspace. Multiple agents.](assets/brand/banner.png)

Zoro is a Windows desktop project for coordinating coding agents in one conversation. The goal is to let you inspect what each agent receives and decide when it may act.

**Research stage · 16 December 2026**

This repository contains design documents and [brand assets](docs/brand/README.md). The first milestone is a fully offline demo. No executable, installer, benchmark results or verified provider integrations are available yet.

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
