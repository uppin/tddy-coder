# oversized-file: workflow_runner.rs

**Location:** `packages/tddy-presenter/src/presenter/workflow_runner.rs`
**Category:** oversized-file
**Detected:** 2026-09-23 — `/pr-wrap` step 3.5 file-length gate on #522 (`#carve` 12/14), production lines counted to the first `#[cfg(test)]`
**Metrics:** **1,015 production lines** of 1,015 total (no `#[cfg(test)]`) · budget 500 · **2.0× over**
**Thresholds breached:** length 1015 > 500
**Restructure:** not designed
**Status:** Open — partially fixed (987 production lines; the three functions below still carry the file) — **unclaimed**
**Moved:** 2026-09-23 — from `packages/tddy-core/src/presenter/workflow_runner.rs` by `#carve` 12/14 (PR #522), with `git mv`
**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seam table is a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-23 | 1015 | first detection, at the file's new home. The size is inherited from `tddy-core`, not grown: one line changed: the Cut 2 call path `crate::changeset::start_goal_for_session_continue` → `crate::workflow::…` |
| 2026-10-08 | 1036 | 1,015 on `origin/master` → 1,036 after `#keyring` 9/9 (#516); split deferred with the developer's consent — see the backlog entry "`#keyring` 9/9 left files over the 500-production-line budget" (2026-10-08): +21, seeding `github_pr_tools_available` into each run's context |
| 2026-12-26 | 1049 | **worse** by 8 (1041 → 1049): `#flat-deps` 1/15 (#1371) passes `DiskFs` to the crates that now take the port; a later `#flat-deps` node edits this file. Split deferred, see the PR |
| 2026-12-26 | 1052 | **worse** by 3 (1049 → 1052): `#flat-deps` 9/15 (#1379), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 987 | **better** by 65 (1,052 → 987): `#flat-deps` 10/15 (#1380) passes the `Fs` port (+16) and moves `run_post_workflow_elicitation_rounds` to `post_workflow_rounds.rs` |
| 2026-12-28 | 987 | **unchanged** (987 → 987): `#flat-api` 4/9 (#1459) renamed three `create_session_dir_*` call sites inside `run_start_goal_without_output_dir` to the creators `tddy-changeset` now owns; the line count is identical to its merge base `a335d0af`. Not split: the PR did not grow the file (alert-only at the step-3.5 gate), and `run_start_goal_without_output_dir` now sits at L289, so the seam table's line anchors above are stale until the next re-measure |
| 2026-12-28 | 986 | **better** by 1 (987 → 986): `#flat-ports` 13/16 (#1485) switched the presenter to the changeset store's `:api` — `use` lines only. Not split: the PR shrank the file (alert-only at the step-3.5 gate) |
| 2026-12-30 | 986 → 1004 | **worse** by 18 in #1609 (`#flat-t4` 56): the engines and the log sink are injected (`WorkflowHost`); the growth is mostly rustfmt wrapping the port calls. Split deferred, see `docs/dev/todo/2026-12-30-flat-t4-workflow-engine-api-grew-oversized-files.md` |

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A | elicitation: `ElicitationContext`, `handle_clarification_round`, `handle_elicitation` (`run_post_workflow_elicitation_rounds` left in #1380) | ~250 |
| B | `run_start_goal_without_output_dir` (L356–633) | ~280 |
| C | `run_workflow` (L634–1015) | ~380 |

Three functions carry the file, and each has its own complexity record (`complexity-workflow-runner-handle-elicitation.md`, `…-run-start-goal-without-output-dir.md`, `…-run-workflow.md`). A three-module split gets every piece under budget. `packages/tddy-integration-tests/tests/workflow_goal_conditions_acceptance.rs` reads this file by path with `include_str!`, so a split must retarget that test too. Prove the seams with `restructure check --deep` before applying them.
