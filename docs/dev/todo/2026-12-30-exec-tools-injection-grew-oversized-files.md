# 2026-12-30 — Injecting the exec tools grew two over-budget files

**Category:** Future enhancement
**Source:** PR #1594 (`#flat-t4` 31), `/pr-wrap` file-length gate

- `packages/tddy-model-registry/src/acp_service.rs`: 672 → 680 production lines
- `packages/tddy-sandbox-runner/src/runner.rs`: 2294 → 2303 production lines

Both budgets are 500. The growth is the injected `ExecTools` port; a split is a restructuring job of
its own, deferred so that a dependency cut does not rewrite the code it touches (#1590 also edits
`runner.rs`). Each is recorded in its crate's `docs/code-issues/`.
