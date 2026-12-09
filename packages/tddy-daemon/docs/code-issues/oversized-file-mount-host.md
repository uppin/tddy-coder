# oversized-file: mount_host.rs

**Location:** `packages/tddy-daemon/src/runtime/mount_host.rs`
**Category:** oversized-file
**Detected:** 2026-12-09 — `/pr-wrap` step 3.5 file-length gate over PR #1187 (`#key-unlock` 1/7);
measured to the first `#[cfg(test)]`
**Metrics:** **511 production lines** · budget 500 · 1.02× over
**Restructure:** not designed — the runtime mount's per-subsystem `bind_*`/`build_*` helpers are the
obvious seams; the daemon is wiring-only by its AGENTS.md, so the split is a mechanical one
**Status:** Open — measured over after #1187 shrank it by two lines (513 → 511); **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-09 | 513 → 511 | #1187: `bind_askpass` reduced to the synchronous `askpass_prompt_asker` (the loopback listener is gone) |

## What would close it

A measured production-line count at or below 500, by a split of the mount's builder methods into
per-concern modules inside `tddy-daemon` (wiring stays in the crate; see its AGENTS.md).
