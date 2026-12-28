# oversized-file: claude_cli_spawn_steps_tests

**Location:** `packages/tddy-agent-launch/src/claude_cli_spawn_steps/claude_cli_spawn_steps_tests.rs`
**Category:** oversized-file
**Detected:** 2026-12-28 — `/pr-wrap` step 3.5 file-length gate on PR #1456 (`#flat-api` 1/9), production lines counted to the first `#[cfg(test)]`
**Metrics:** **835 production lines** (835 on the merge-base `a335d0afd` before the PR) · budget 500 · 1.67× over
**Thresholds breached:** length 835 > 500
**Restructure:** not designed
**Status:** Open — unclaimed; already over budget before #1456 (835 → 835); the split is not this PR's work — #1456 is the mechanical `tddy_service::` → `tddy_service_interface::` path rename with a no-behaviour-change boundary, and dependent #1478 shares files of the `#flat-api` streak
**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seams are a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-28 | 835 → 835 | #1456 (`#flat-api` 1/9): touched by it and **unchanged by it** — the mechanical `tddy_service::` → `tddy_service_interface::` path rename only (rustfmt reflow on the renamed lines). First recorded here because the gate alerted on this file while the PR touched it; the overage predates the PR |
