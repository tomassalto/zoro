# Resuming Zoro

The last verified baseline for this note is [PR #2](https://github.com/tomassalto/zoro/pull/2), commit `4cdc7af`. It contains the single-run model and Windows checks. The first scripted handoff is tracked separately in [PR #3](https://github.com/tomassalto/zoro/pull/3). Check its status before assuming the example exists on main.

## Reconcile before editing

1. Run `git status -sb` and `git log -1 --oneline`. Preserve uncommitted changes. A local branch can include work absent from GitHub.
2. When connected, run `git fetch origin main` and `git log --oneline origin/main..HEAD`. Check [open PRs](https://github.com/tomassalto/zoro/pulls) and [Windows checks](https://github.com/tomassalto/zoro/actions) for the exact revision. Offline, mark the remote state unknown.
3. Read the relevant [handoff](HANDOFF.md), the affected module and its tests. Use [the product scenario](../../PRODUCT.md) for acceptance criteria. Report any discrepancy before building on it.

Update this baseline when a milestone lands. Keep transient task status in its PR. The [learning index](LEARNING.md) is optional background.
