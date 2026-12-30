# oversized-file: start_request_checks

**Location:** `packages/tddy-agent-launch/src/start_request_checks.rs`
**Category:** oversized-file
**Detected:** 2026-12-28 — `/pr-wrap` step 3.5 file-length gate on PR #1456 (`#flat-api` 1/9), production lines counted to the first `#[cfg(test)]`
**Metrics:** **500 production lines** (500 on the merge-base `a335d0afd` before the PR) · budget 500 · 1.00× over
**Thresholds breached:** length 500 > 500
**Restructure:** not designed
**Status:** Open — unclaimed; already over budget before #1456 (500 → 500); the split is not this PR's work — #1456 is the mechanical `tddy_service::` → `tddy_service_interface::` path rename with a no-behaviour-change boundary, and dependent #1478 shares files of the `#flat-api` streak
**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seams are a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-28 | 500 → 500 | #1456 (`#flat-api` 1/9): touched by it and **unchanged by it** — the mechanical `tddy_service::` → `tddy_service_interface::` path rename only (rustfmt reflow on the renamed lines). First recorded here because the gate alerted on this file while the PR touched it; the overage predates the PR |
| 2026-12-30 | 500 → 501 | **worse** by 1 (#flat-t4 65): the call passes `&OsUserDirs` (or the reflowed feed argument) to a signature that now takes the port. Split deferred: under the 5-line bound |
