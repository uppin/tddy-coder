# 2026-12-30 — Registering the engine's executors grew two oversized files

`#flat-t4` 58 (#1595) registers the LSP and restructure executors with `tddy-tool-engine` beside the
relay. Production lines: `tddy-daemon/src/runtime/mount_host.rs` 598 -> 602,
`tddy-sandbox-app/src/main.rs` 1,035 -> 1,037 (budget 500).

Not split in that PR: a move-only refactor node does not restructure its callers. What would close it
is in each file's code-issue record
([mount_host](../../../packages/tddy-daemon/docs/code-issues/oversized-file-mount-host.md),
[main](../../../packages/tddy-sandbox-app/docs/code-issues/oversized-file-main.md)).
