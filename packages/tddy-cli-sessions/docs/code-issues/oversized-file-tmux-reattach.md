# oversized-file: tmux_reattach.rs

**Location:** `packages/tddy-cli-sessions/src/cli_session_manager/tmux_reattach.rs`
**Category:** oversized-file
**Detected:** 2026-12-05 — `/pr-wrap` step 3.5 file-length gate on #1141 (`#bounds` 9/13), production lines counted to the first `#[cfg(test)]`
**Metrics:** **534 production lines** · budget 500 · **1.07× over**
**Thresholds breached:** length 534 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**. Deferred to the #bounds sweep node (operator 2026-12-05)

**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seams are a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-05 | 525 → 534 | #1141 (`#bounds` 9/13): `watch_until_gone` jumps to its cap on a terminal `TmuxUnreachable` and logs the reason once per transition. Not split in this PR: Deferred to the #bounds sweep node (operator 2026-12-05) |

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A | the `DetachWatch` watcher (`Watchers`, `watch_until_gone`, ~230) | `TmuxRun`, `classify_main_exit` and the manager wiring |

Prove the seam with `restructure check --deep` before applying it.
