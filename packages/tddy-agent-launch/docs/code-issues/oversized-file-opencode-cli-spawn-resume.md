# oversized-file: resume.rs

**Location:** `packages/tddy-agent-launch/src/opencode_cli_spawn/resume.rs`
**Category:** oversized-file
**Detected:** 2026-12-14 — `/pr-wrap` step 3.5 file-length gate over PR #1239 (`#host-launch` 5/5);
measured to the first `#[cfg(test)]`
**Metrics:** **605 production lines** (598 on `origin/master` `3a2e81633`) · budget 500 · 1.08× over
**Restructure:** not designed — the resume-path worktree repo-url lookup block inside
`resume_cli_harness_session` beside the manifest call is the obvious seam
**Status:** Open — already over on the base, grown +20 by #1239; split deferred to a follow-up
after the `#host-launch` stack lands (n3 owns this file's resume path — the stack rule — and the
operator ruling defers all splits in this streak) — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-14 | 521 → 541 | #1239: the resume resolves the session worktree's repository through its registered project and carries the worktree set in the manifest. Not split: stack rule plus operator ruling |
| 2026-12-18 | 541 → 580 | #1246 (`#session-isolation` 4/5): the resume places `<session_dir>/session.json` plus the `bin/tddy-tools` wrapper instead of the worktree pointer (`resume_cli_harness_session` 231 → 270 by brace count). Not split: the dependent #1247 touches this file, so the split waits for the post-stack follow-up |
| 2026-12-19 | 580 → 579 | #1243 (`#orch-git-ssh` 1/2): the `owner_subject` backfill condition lost its `metadata.target.is_some() &&` term (net −1); measured to the first `#[cfg(test)]` on `origin/master` (`bac77e142`) and HEAD. Not split: unclaimed |
| 2026-12-19 | 579 → 579 | #1249 (`#orch-git-ssh` 2/2): unchanged — the resume wraps its exit hook to end the session's token-file renewal and keeps the renewal once the launch succeeds, without growing the file (the `in_tmux` local replaced three repeated `meta.tmux_session.is_some()` arguments). Measured to the first `#[cfg(test)]` on `origin/master` (`876280622`) and HEAD. Not split: unclaimed; the operator deferred splits on 2026-12-19 |
| 2026-12-20 | 584 → 594 | #1270 (host-level launch script store, operator decision B): the resume derives its tddy home from the session dir and reads the gate and worktree scripts from the host-level store, failing on a store error. 584 is `origin/master` `c99b4d94`. Not split: the operator deferred all six on 2026-12-20 — [2026-12-20-oversized-files-grown-by-host-launch-store.md](../../../../docs/dev/todo/2026-12-20-oversized-files-grown-by-host-launch-store.md) |
| 2026-12-21 | 598 → 605 | the supervised start-as-user fix: the resume resolves the session user's shell and passes it to the mint and the slot-file/pointer step. 598 is `origin/master` `3a2e81633`. Not split: unclaimed, under the operator's standing deferrals; the growth is flagged to the orchestrator for consent |
| 2026-12-26 | 608 → 612 | **worse** by 4: `#flat-deps` 7/15 (#1377) passes the git program in (`git: &GitProgram` or a resolver; signature growth, no concern moved in). Not split: [2026-12-25-git-program-threading-grew-oversized-files.md](../../../../docs/dev/todo/2026-12-25-git-program-threading-grew-oversized-files.md) |
| 2026-12-26 | 607 | **better** by 5 (612 → 607): `#flat-deps` 15/15 (#1385) passes the `Fs` port here and moves a block into a child module. Still over budget |
| 2026-12-30 | 609 → 605 | **better** by 4 in #1599 (`#flat-t4` 29): the session user's shell is the port, so the casts go. Still over budget |
| 2026-12-30 | 605 → 606 | **worse** by 1 (#flat-t4 65): the call passes `&OsUserDirs` (or the reflowed feed argument) to a signature that now takes the port. Split deferred: under the 5-line bound |
| 2026-12-31 | 606 → 607 | **worse** by 1 in #1656 (`#flat-t4` 53): the resume takes the launch scripts it is given. Split not done: the node adds only injection |

## What would close it

A measured production-line count at or below 500, by moving the repo-url lookup beside the
manifest call it feeds (one helper returning the set), leaving only the resume assembly in the
parent.
