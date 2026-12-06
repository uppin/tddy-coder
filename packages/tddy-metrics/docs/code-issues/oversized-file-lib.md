# oversized-file: tddy-metrics/src/lib.rs

**Location:** `packages/tddy-metrics/src/lib.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 — `/pr-wrap` step 3.5 file-length gate on #1145 (`#bounds` 13/13), production lines counted before the first `#[cfg(test)]`
**Metrics:** **716 production lines** (364 at the PR's merge-base `origin/master`) · budget 500 · **1.4× over**
**Thresholds breached:** length 716 > 500
**Restructure:** split the limit families (`LimitFamilies`, `register_limit_family`, `encode_limits`, `limit_labels`, `gauge_value` — ~120 lines) and the samples/snapshot surface (`MetricSample`, the `Counted`/`SeenGauge` helpers and their `LabelPairs` impls — ~180 lines) into sibling modules (`limits.rs`, `samples.rs`) under `/code-restructuring`, same green before and after
**Status:** Open — this PR grew it +352: the four LiveKit families and their label structs and methods, the `listener` label on `RpcLabels`, the `samples()` snapshot with the `Counted`/`SeenGauge` seen-set bookkeeping, and the corresponding `LabelPairs` impls. All of it is `#bounds` n13's own surface, added as one feature. Deferred to the #bounds sweep node (operator 2026-12-05)

## Measurement history

| Run | Lines | Note |
|---|---|---|
| 2026-12-06 | 364 → 716 (+352) | #1145 (`#bounds` 13/13): the LiveKit families, the `listener` label, `samples()` and its seen-set helpers. First record for this file. Deferred to the #bounds sweep node (operator 2026-12-05) |
