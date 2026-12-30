# oversized-file: coding_agent.rs

**Location:** `packages/tddy-session-agents/src/coding_agent.rs`
**Category:** oversized-file
**Detected:** 2026-12-30 by the `/pr-wrap` step 3.5 file-length gate on PR #1604 (lines before the
first `#[cfg(test)]`)
**Metrics:** **508 production lines** · budget 500
**Thresholds breached:** length 508 > 500
**Restructure:** small — one seam, `/code-restructuring`
**Status:** Open — unclaimed

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-30 | 514 → 508 | first recorded; over budget before #1604, which takes 6 lines off |

## What would close it

Move the usage half (`acp_usage_tap`, `register_usage_conversation` and its test module) into its own
module.
