# Roadmap and decision gates

**Current phase — research and design.** The Windows Rust environment is installed. Zoro has a visual identity. Application implementation and provider account tests are pending. The order below is proposed.

| Gate | Smallest useful check after approval | Decision |
| --- | --- | --- |
| Offline core | Run the [review scenario](PRODUCT.md) with scripted events and no network. Inject cancellation, duplicate events and a stale approval. | Proceed only if one handoff occurs, denied actions stay blocked and replay is deterministic. |
| Windows UI | Render the same transcript in GPUI with a multiline composer, variable-height Markdown rows and an approval dialog. | Check keyboard, Narrator, IME, scaling and [performance](docs/performance/methodology.md). Reproduce blockers in Iced before considering a web UI. |
| Codex | Check local availability and login first. In an isolated fixture test one authorized turn, rejection and interruption. | Verify the active billing route and observable capabilities before enabling live use. |
| Devin | Negotiate ACP capabilities and check login. Test one bounded local review and cancellation under the same cost rules. | Keep cloud delegation disabled pending separate evidence. |
| Combined workflow | Show both agents in one timeline and inspect exactly what crosses the boundary. | Stop if permissions, spending or recipient identity are unclear. |

## Release intent

- **0.1** — offline desktop demo, persistent history, keyboard navigation and reproducible fixtures.
- **0.2** — independently verified live adapters with explicit limits.
- **0.3** — bounded collaboration, supervised context reduction and recovery.
- **Later** — isolated Git workspaces, diff review, optional local or HTTP models, packaging and public benchmarks.

Before distribution, review the project and dependency licenses, choose a license with the owner, test installation and removal on a clean Windows machine and document known limitations. Record major choices in the [decision log](docs/decisions/README.md).
