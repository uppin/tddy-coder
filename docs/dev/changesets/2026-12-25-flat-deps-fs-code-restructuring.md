# 2026-12-25 — The restructuring engine takes the filesystem port from its caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/fs-code-restructuring` (stack `fs-contract`, 3 of 10)
**PR:** `#1378` (`#flat-deps` 8/15)
**Snapshot mode:** full

## Summary

Cuts the deep → deep edge `tddy-code-restructuring` → `tddy-fs` without changing behaviour. The engine depends on
`tddy-fs-contract` (its tests on `tddy-fs-testing`) and builds no filesystem: its caller passes the port. The port is
described in [`filesystem-port.md`](../../../packages/tddy-fs/docs/filesystem-port.md).

## Technical changes

- **The `DiskFs`-defaulting forms are deleted** (`hash_file`, `apply_workspace_edit`, `Journal::load`,
  `Options::default`, `PlanStore::new`, `RustSupport::default`, …): the `_on` / `with_fs` forms stay under their names,
  and `Options::new(fs)` replaces `Default`.
- `SupportRegistry::with_builtins`, `RustSupport` and `RustBackend`'s constructors take the port;
  `RustSupport::claims_source` answers whether a file is Rust's without one.
- Reads inside the engine that bypassed an injected port (module paths, manifests, journal and ledger records) use it.
- `tddy-index-daemon`, `tddy-tools` and the `tddy-zed-extensions` tests, which keep a `tddy-fs` row, pass `DiskFs`;
  the daemon passes its `WorkspaceIndex` port where it has one.
- New modules, so that no file over the length budget grows: `backends/rust/construction.rs`,
  `backends/rust/item_move/users.rs` and `runner/entry_points/check_entry_points/item_anchor_findings.rs`; the
  index daemon builds a plan store in `plan_flush.rs`.
- **Rows deleted:** `P438`, from `tools/flat-dependencies/allowlist.json` and `MAY_STAY`.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 568 | 567 |
| `T` rows | 68 | 68 |
| Deep fan-in of `tddy-fs` | 50 | 49 |

## Left open

Some existence checks in the engine still go to the disk past the port, listed in
[the backlog](../todo/2026-12-26-code-restructuring-existence-checks-outside-port.md).
