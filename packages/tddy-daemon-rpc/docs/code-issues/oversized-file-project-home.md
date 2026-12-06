# oversized-file: project_home.rs

**Location:** `packages/tddy-daemon-rpc/src/exec_tool/project_home.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 — `/pr-wrap` step 3.5 file-length gate on #1144 (`#bounds` 12/13), production lines counted to the first `#[cfg(test)]`
**Metrics:** **518 production lines** at #1128's head (515 at #1144's, 501 at #1144's merge-base) · budget 500 · **1.04× over**
**Thresholds breached:** length 518 > 500 — the file was already 501 (over budget) at the merge-base; #1144 grew it by 14 (the `DaemonProjectHome::metrics_store` field and the `is_metrics_tool` dispatch arm), #1128 by 3 more (the `is_host_tool` dispatch arm)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — **unclaimed**

Deferred to the #bounds sweep node (operator 2026-12-05): no restructuring or large-file split is
done in a #bounds green or wrap; the split lands with the sweep. #1128's wrap deferred it again by
the same standing instruction ("NO code restructuring or file splits: where a size or code-issues
gate asks for one, write a deferral record instead"), recorded in
`docs/dev/todo/2026-12-06-host-tools-deferred-oversized-file-splits.md`.

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-06 | 501 → 515 | #1144 (`#bounds` 12/13): the metrics tools' dispatch arm and the `metrics_store` field added 14 production lines to a file already one over budget |
| 2026-12-06 | 515 → 518 | #1128 (`#host-roster` 9/10): the host tools' dispatch arm beside the task tools' one; the split stays deferred (operator instruction, both runs) |
| 2026-12-06 | 518 → 534 (+16) | #1160 (`#app-debug` n1): the app-debug dispatch arm at the top of the family chain and the offered-catalog widening that appends its defs when the gate offers them. The split stays deferred (operator 2026-12-06, same standing instruction), recorded in `docs/dev/todo/2026-12-06-app-debug-deferred-oversized-file-splits.md` |

## What would close it — candidate seams (not proven)

Split the per-tool-family modules the file already delegates to (`automations/`, `lifecycle/`,
`listing/`, `metrics/`): the `DaemonProjectHome` struct, its constructor and the long
`execute_tool` dispatch chain are the remaining mass. Anchor with `tddy-tools restructure anchors`,
never by hand, then prove the seams with `restructure check --deep` against a warm index
(`./run-index-daemon`).
