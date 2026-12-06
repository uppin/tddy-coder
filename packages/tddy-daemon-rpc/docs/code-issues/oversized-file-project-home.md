# oversized-file: project_home.rs

**Location:** `packages/tddy-daemon-rpc/src/exec_tool/project_home.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 — `/pr-wrap` step 3.5 file-length gate on #1144 (`#bounds` 12/13), production lines counted to the first `#[cfg(test)]`
**Metrics:** **515 production lines** at this PR's head, 501 at its merge-base (`52c68b1e8`) · budget 500 · **1.03× over**
**Thresholds breached:** length 515 > 500 — the file was already 501 (over budget) at the merge-base, and this PR grew it by 14 (the `DaemonProjectHome::metrics_store` field and the `is_metrics_tool` dispatch arm)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — **unclaimed**

Deferred to the #bounds sweep node (operator 2026-12-05): no restructuring or large-file split is
done in a #bounds green or wrap; the split lands with the sweep.

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-06 | 501 → 515 | #1144 (`#bounds` 12/13): the metrics tools' dispatch arm and the `metrics_store` field added 14 production lines to a file already one over budget |

## What would close it — candidate seams (not proven)

Split the per-tool-family modules the file already delegates to (`automations/`, `lifecycle/`,
`listing/`, `metrics/`): the `DaemonProjectHome` struct, its constructor and the long
`execute_tool` dispatch chain are the remaining mass. Anchor with `tddy-tools restructure anchors`,
never by hand, then prove the seams with `restructure check --deep` against a warm index
(`./run-index-daemon`).
