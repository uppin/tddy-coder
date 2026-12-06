# 2026-12-05 — The session-start code-index warm is removed

**Type:** Fix

`code_index_warmup.rs`, `IndexWarmupObserver` and `warm_for_session*` are deleted. `drain_warm` lives in
`code_session.rs`, where the Code pane's warm is its only caller. The index loads on first use; see
[Loading the code index](../architecture.md#loading-the-code-index).

Cross-package record: `docs/dev/changesets/2026-12-05-lazy-code-index.md`.
