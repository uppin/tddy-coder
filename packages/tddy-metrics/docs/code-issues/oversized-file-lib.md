# oversized-file: tddy-metrics/src/lib.rs

**Location:** `packages/tddy-metrics/src/lib.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 — `/pr-wrap` step 3.5 file-length gate on #1145 (`#bounds` 13/13), production lines counted before the first `#[cfg(test)]`
**Metrics:** **717 production lines** (364 at #1145's merge-base `origin/master`) · budget 500 · **1.4× over**
**Thresholds breached:** length 716 > 500
**Restructure:** split the limit families (`LimitFamilies`, `register_limit_family`, `encode_limits`, `limit_labels`, `gauge_value` — ~120 lines) and the samples/snapshot surface (`MetricSample`, the `Counted`/`SeenGauge` helpers and their `LabelPairs` impls — ~180 lines) into sibling modules (`limits.rs`, `samples.rs`) under `/code-restructuring`, same green before and after
**Status:** Open — last grew +1 by #1168 (`#bounds` n17, 2026-12-06): the `pub mod process_tree;` line. Deferred to the #bounds sweep node (operator 2026-12-05)

## Measurement history

| Run | Lines | Note |
|---|---|---|
| 2026-12-06 | 364 → 716 (+352) | #1145 (`#bounds` 13/13): the LiveKit families, the `listener` label, `samples()` and its seen-set helpers. First record for this file. Deferred to the #bounds sweep node (operator 2026-12-05) |
| 2026-12-06 | 716 → 717 (+1) | #1168 (`#bounds` n17): `pub mod process_tree;`. Deferred to the #bounds sweep node (operator 2026-12-05) |
