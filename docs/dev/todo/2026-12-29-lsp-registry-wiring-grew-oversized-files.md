# The LSP registry wiring grew two oversized files

**Found:** 2026-12-29, the file-length gate on #1545 (`#flat-t4` 6).

`tddy-daemon` `runtime/mount_host.rs` (580 → 584 production lines) and `tddy-sandbox-app` `main.rs`
(1,027 → 1,031) each build the `LspRegistry` their executor is handed. Both were over the 500-line
budget already.

**Why not fixed there:** the four lines are the injection the change exists for, and splitting either
file is a restructuring of code the change does not otherwise touch, while other `#flat-t4` nodes edit
the same wiring.

**What closes it:** the splits their code-issue records describe
([mount_host](../../../packages/tddy-daemon/docs/code-issues/oversized-file-mount-host.md),
[main](../../../packages/tddy-sandbox-app/docs/code-issues/oversized-file-main.md)).
