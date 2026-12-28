# oversized-file: generator

**Location:** `packages/tddy-codegen/src/generator.rs`
**Category:** oversized-file
**Detected:** 2026-12-28 — `/pr-wrap` step 3.5 file-length gate on PR #1456 (`#flat-api` 1/9), production lines counted to the first `#[cfg(test)]`
**Metrics:** **1120 production lines** (1119 on the merge-base `a335d0afd` before the PR) · budget 500 · 2.24× over
**Thresholds breached:** length 1120 > 500
**Restructure:** not designed
**Status:** Open — unclaimed; already over budget before #1456 (1119 → 1120, +1 reflow here); the split is not this PR's work — #1456 is the mechanical `tddy_service::` → `tddy_service_interface::` path rename with a no-behaviour-change boundary, and dependent #1478 shares files of the `#flat-api` streak
**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seams are a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-28 | 1119 → 1120 | #1456 (`#flat-api` 1/9): touched by it and grown by 1 — rustfmt reflow of the mechanical `tddy_service::` → `tddy_service_interface::` rename, no content added. First recorded here because the gate alerted on this file while the PR touched it; the overage predates the PR. Not split: a no-behaviour-change refactor node may not restructure its callers, and dependent #1478 shares files of the streak |
