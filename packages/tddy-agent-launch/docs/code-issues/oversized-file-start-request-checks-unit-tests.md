# oversized-file: start_request_checks_unit_tests

**Location:** `packages/tddy-agent-launch/src/start_request_checks_unit_tests.rs`
**Category:** oversized-file
**Detected:** 2026-12-28 — `/pr-wrap` step 3.5 file-length gate on PR #1456 (`#flat-api` 1/9), production lines counted to the first `#[cfg(test)]`
**Metrics:** **564 production lines** (562 on the merge-base `a335d0afd` before the PR) · budget 500 · 1.13× over
**Thresholds breached:** length 564 > 500
**Restructure:** not designed
**Status:** Open — unclaimed; already over budget before #1456 (562 → 564, +2 reflow here); the split is not this PR's work — #1456 is the mechanical `tddy_service::` → `tddy_service_interface::` path rename with a no-behaviour-change boundary, and dependent #1478 shares files of the `#flat-api` streak
**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seams are a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-28 | 562 → 564 | #1456 (`#flat-api` 1/9): touched by it and grown by 2 — rustfmt reflow of the mechanical `tddy_service::` → `tddy_service_interface::` rename, no content added. First recorded here because the gate alerted on this file while the PR touched it; the overage predates the PR. Not split: a no-behaviour-change refactor node may not restructure its callers, and dependent #1478 shares files of the streak |
