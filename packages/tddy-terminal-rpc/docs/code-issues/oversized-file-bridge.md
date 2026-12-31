# oversized-file: bridge.rs

**Location:** `packages/tddy-terminal-rpc/src/bridge.rs`
**Category:** oversized-file
**Detected:** 2026-10-25 — `/pr-wrap` step 3.5 on PR #760 (`#term-snapshot` 1/4)
**Metrics:** **839 production lines** (2026-12-13; no `#[cfg(test)]` block) · budget 500 · **1.7× over**
**Thresholds breached:** length 839 > 500
**Restructure:** `extract_module --to_file` — `/code-restructuring` territory
**Status:** Open — regressed 2026-10-25 (682 → 829 in #761), regressed 2026-12-13 (829 → 839) — **unclaimed**
**Related:** `complexity-bridge-open-replay-ack-live.md`, `complexity-bridge-spawn-live-bridge.md` (all in this file)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-10-25 | 670 | first detection; already 561 on `origin/master`, 561 → 670 in PR #760: the `SNAPSHOT` open (`open_snapshot`), the snapshot and refusal frames on `FrameIdentity`, offset stamping on live frames and the input refusal frame. Decomposition deferred with the developer's consent: the file is stack-shared — `#term-snapshot` 2/4–4/4 (#761, #762, #763) modify it too |
| 2026-10-25 | 682 | +12 later in PR #760: the bidi input forwarder moved into its own `spawn_input_forwarder` (watchers open without the lease; every data chunk is judged on its own). Still deferred, same reason |
| 2026-10-25 | 829 | +147 in PR #761 (`#term-snapshot` 2/4): mid-stream resync — `LiveOutput` (offset stamping plus `resync`), `resync_requested`, `send_resync`, the `Weak` session handle the bridge task holds, the `OutputHalf` the input forwarder signals through, and `forward_chunk` split out of the forwarder; roughly a third of the growth is doc comments. Decomposition still deferred with the developer's consent (code issues may be deferred in this stack; `bridge.rs` is shared with #762 and #763). `LiveOutput` and its two helpers are a ready-made `bridge/live.rs` seam |
| 2026-12-13 | 839 | +10 in #1230 (`#term-scroll` 2/2): the `window_lines` clamp in `serve_get_terminal_history_with` (the live-path branch and its comment). The recorded path's twin clamp lives in `service/recorded_history.rs` |
| 2026-12-30 | 846 → 843 | **better** by 3 in #1622 (`#flat-t4` 45): `MAIN_TERMINAL_ID` moved to the crate's interface. Still over budget; stays open |

## What the tool found

The file holds the frame constructors (`FrameIdentity`), the three open modes (TAIL / FROM_OFFSET in
`open_replay_ack_live`, SNAPSHOT in `open_snapshot`), the live bridge, and the bidi entry point with
its input forwarder.

## Why it matters here

The open modes and the live bridge are where every terminal-wire change lands; a 670-line file with
three functions at nesting 6 is read in full for each.

## What would close it

Split the per-mode opens (`open_replay_ack_live`, `open_snapshot`) from the live bridge and the
bidi input forwarder — e.g. `bridge/open.rs`, `bridge/live.rs`, `bridge/input.rs` — after the
`#term-snapshot` stack lands. Anchor and prove the seams with `tddy-tools restructure`.
