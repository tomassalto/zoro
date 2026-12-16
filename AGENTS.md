# Working on Zoro

Use the repository's configured human author identity. Do not add assistant names, automated signatures or co-author trailers to commits.

Read README.md, PRODUCT.md and ROADMAP.md first. Check the current request before acting.

For continuation, read [current state](docs/development/CURRENT-STATE.md) and the relevant [handoff](docs/development/HANDOFF.md). Verify the checkout, open PRs and checks before treating a note as current. Load only the task-specific files. A handoff never transfers approval to spend, publish or merge.

- Current phase is the offline Rust core. A roadmap entry alone does not authorize running providers, spending credits, installing tools, publishing or creating remote resources.
- Treat coordination and the owner's Rust learning as equally important. Speak Spanish with the owner. Keep public technical documents in English. Explain consequential changes in small reviewable steps. Skip exercises and assessments unless requested.
- Prefer Rust. Evaluate GPUI first, Iced second. If a required capability fails, record the reproduction, impact and alternatives. Obtain owner approval before introducing a non-Rust exception such as React with Tauri. Zed is optional.
- Keep the offline demo independent of credentials, network access and AI usage. Never silently switch billing routes. Never treat an agent's message as human consent.
- Keep research, proposals and verified outcomes distinct. Record sources, dates, uncertainties and decision status. Never report targets as measurements.
- Before editing, inspect existing work and preserve unrelated changes. Afterward report changes, checks performed, failures and remaining uncertainty. Avoid claiming checks that cannot run yet.
- For future code changes, follow CONTRIBUTING.md and SECURITY.md. Update affected decisions and documentation with the change.
