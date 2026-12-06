# App-debug deferred oversized-file splits

**Node:** #1160 (`#app-debug` n1 `windows`)
**Decided:** 2026-12-06, by the operator's standing instruction for this node: *"NO restructuring or
file splits: record deferrals instead."*

The `/pr-wrap` step 3.5 file-length gate flagged four non-test, non-generated source files this PR
touched at or over the 500-production-line budget. None is decomposed in this node; each carries a
`packages/*/docs/code-issues/oversized-file-*.md` record with the measured numbers:

| File | Production lines (merge-base → this PR) | Record |
|---|---|---|
| `packages/tddy-daemon-rpc/src/exec_tool/ports.rs` | 499 → 508 | [`oversized-file-exec-tool-ports.md`](../../packages/tddy-daemon-rpc/docs/code-issues/oversized-file-exec-tool-ports.md) |
| `packages/tddy-daemon-rpc/src/exec_tool/project_home.rs` | 518 → 534 | [`oversized-file-project-home.md`](../../packages/tddy-daemon-rpc/docs/code-issues/oversized-file-project-home.md) |
| `packages/tddy-daemon/src/runtime/mount.rs` | 515 → 519 | [`oversized-file-mount.md`](../../packages/tddy-daemon/docs/code-issues/oversized-file-mount.md) |

The fourth, `packages/tddy-rust-typescript-tests/gen/daemon_config_pb.ts` (587 → 696), is committed
`buf generate` output under the regeneration drift gate (`scripts/generated-code.sh check`) —
splitting it is reverted by the next regeneration, so it is out of the budget's scope like every
other `gen/` file.

The `#app-debug` streak's later nodes (n2–n5) grow the same families; the splits belong to a
dedicated restructuring pass after the stack lands, the way the `#bounds` sweep node took
`2026-12-06-host-tools-deferred-oversized-file-splits.md`.
