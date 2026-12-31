# oversized-file: cli_session_worktree.rs

**Location:** `packages/tddy-agent-launch/src/cli_session_worktree.rs`
**Category:** oversized-file
**Detected:** 2026-11-30 — `/pr-wrap` step 3.5 file-length gate on `fix/remote-clone-deadline`, production lines counted to the first `#[cfg(test)]`
**Metrics:** **544 production lines** · budget 500 · **1.09× over**
**Thresholds breached:** length 544 > 500
**Restructure:** not designed
**Status:** Open — regressed 2026-12-19 (581 → 667, still over budget); **unclaimed**
**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seams are a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-11-30 | 544 | first detection. Was 547 on `master`; `fix/remote-clone-deadline` shrank it by 3 (the remote setup budget lives in `tddy-git`), so it was not grown here |
| 2026-11-30 | 576 | `fix/remote-call-visibility-and-cleanup` grew it by 32: `ProgressCalls::started`/`output` (changeset step 6), the ≈30 the changeset planned and recorded as ⚠ DURING — a deferral, the engine-only moves being out of a bug fix's scope. The dependent PR #1083 also touches this file, so the split is deferred to a follow-up branch after the stack lands |
| 2026-12-04 | 576 → 576 | touched by #1106 (n34) and **unchanged by it**: `remote_worktree_through` became `pub(crate)` so `workspace_placement.rs` reuses the remote cut instead of copying it; one line changed in place. Production lines counted to the first `#[cfg(test)]` on the merge-base and HEAD. Still open — the split (seam A) remains deferred |
| 2026-12-19 | 581 → 667 | #1252 (`#supervised-rpi5` 4/5): +86 — supervised cross-user routing (`project_repo_root_for_user`, shell-backed home-worktree / `announce_local_cut` / `RepoPath` verification through `tddy-git::as_user_worktree`). Touched, not closed; the split stays deferred because dependent node `n5` shares the file |
| 2026-12-21 | 667 → 668 | #1272 (`#start-tab` 2/8): one arm in `ProgressCalls::report` mapping `Attached` → `OUTCOME_ATTACHED`. Touched, grown by one line, not split — a one-line outcome mapping does not carry a 200-line seam extraction, and no open `#start-tab` node touches this file. Still over budget, stays open |
| 2026-12-24 | 658 → 650 | #1325 (`#bazel-rust-2` 16/19): shrank by 8 production lines by routing the local cut through `tddy_session_split::worktree_cut::WorktreeCut`. Still over budget; stays open |
| 2026-12-26 | 661 → 674 | **worse** by 13: `#flat-deps` 7/15 (#1377) passes the git program in (`git: &GitProgram` or a resolver; signature growth, no concern moved in). Not split: [2026-12-25-git-program-threading-grew-oversized-files.md](../../../../docs/dev/todo/2026-12-25-git-program-threading-grew-oversized-files.md) |
| 2026-12-26 | 689 | **worse** by 15 (674 → 689): `#flat-deps` 9/15 (#1379), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 690 | **worse** by 1 (689 → 690): `#flat-deps` 10/15 (#1380), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 691 | **worse** by 1 (690 → 691): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 637 | **better** by 54 (691 → 637): `#flat-deps` 15/15 (#1385) passes the `Fs` port here and moves a block into a child module. Still over budget |
| 2026-12-28 | 637 → 637 | #1461 (`#flat-api` 6/9): the test modules' `InMemoryShell` imports moved from the crate's `test-support` feature to the testing part (`tddy-remote-shell-testing`); production code untouched. Touched, unchanged; still over budget, stays open |
| 2026-12-30 | 654 → 657 | **worse** by 3 in #1599 (`#flat-t4` 29): rustfmt reflow of calls that now pass `shell.as_ref()`. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-as-user-process-port-follow-ups.md) |
| 2026-12-30 | 657 → 659 | **worse** by 2 (#flat-t4 65): the call passes `&OsUserDirs` (or the reflowed feed argument) to a signature that now takes the port. Split deferred: under the 5-line bound |
| 2026-12-31 | 659 -> 666 | **worse** by 7 in #1620 (`#flat-t4` 52): the index start takes the `SemanticIndexer` port and builds the env pair here. Split deferred: no concern moved in |

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A | the remote cut: `remote_worktree`, `remote_worktree_through`, `record_the_cut_branch`, `remote_cut_base`, `recorded_by` / `ProgressCalls` | ~200 |

Prove the seam with `restructure check --deep` before applying it.
