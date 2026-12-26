# oversized-file: writer.rs

**Location:** `packages/tddy-workflow-recipes/src/writer.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by `/pr-wrap` step 3.5 (production lines up to the first `#[cfg(test)]`)
**Metrics:** **501 production lines** · budget 500
**Thresholds breached:** length 501 > 500
**Restructure:** not required — one small extraction brings it under budget
**Status:** Open — unclaimed

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 608 → 501 | first record: #1381 (`#flat-deps` 11/15) deleted the `DiskFs` convenience forms and kept the `_on` ones. Shrank, not grown |

## What would close it

Move the `demo-plan.md` writer and reader (`write_demo_plan_file_on`, `write_demo_results_file_on`,
`read_demo_plan_file_on`) to a module of their own.
