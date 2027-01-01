# oversized-file: opencode_cli_spawn.rs

**Location:** `packages/tddy-agent-launch/src/opencode_cli_spawn.rs`
**Category:** oversized-file
**Detected:** 2026-12-19 — `/pr-wrap` step 3.5 file-length gate over PR #1249 (`#orch-git-ssh` 2/2);
measured to the first `#[cfg(test)]`
**Metrics:** **556 production lines** (549 on `origin/master` `3a2e81633`) · budget 500 · 1.09× over
**Restructure:** not designed — nearly all of the file is `start_cli_harness_session` (482 lines,
see `complexity-opencode-cli-spawn-start-cli-harness-session.md`); its phases (route and identity,
wiring, slot files and pointer, launch, workflow hand-off) are the obvious seams
**Status:** Open — already over on the base, grown +9 by #1249; split deferred by the operator on
2026-12-19, no sweep planned (`docs/dev/todo/2026-12-19-agent-launch-oversized-files-grown-by-token-renewal.md`) — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-19 | 535 → 544 | first detection, at #1249's wrap gate: the start begins the session's token file and its renewal, exports the file, wraps the exit hook and keeps the renewal once the launch succeeds — one call each into `agent_token_renewal` plus the `CliSessionStart.renewal_site` field. The file was already 35 over budget on `origin/master` |
| 2026-12-20 | 544 → 549 | #1270 (host-level launch script store, operator decision B): the start builds one `LaunchScriptStore`, reads the gate and the worktree scripts from the tddy home, and fails on a store error. Not split: the operator deferred all six on 2026-12-20 — [2026-12-20-oversized-files-grown-by-host-launch-store.md](../../../../docs/dev/todo/2026-12-20-oversized-files-grown-by-host-launch-store.md) |
| 2026-12-21 | 549 → 556 | the supervised start-as-user fix: the start resolves the session user's shell (`session_user_shell`) and passes it to the mint and the slot-file/pointer step. Measured on `origin/master` `3a2e81633` and HEAD. Not split: unclaimed, under the operator's standing deferrals of 2026-12-19/20; the growth is flagged to the orchestrator for consent |
| 2026-12-24 | 559 → 559 | #1325 (`#bazel-rust-2` 16/19): threaded `worktree_cut` port into `WorkspacePlacement::CutLocal` with zero net production-line growth. Still over budget; stays open |
| 2026-12-26 | 559 → 563 | **worse** by 4: `#flat-deps` 7/15 (#1377) passes the git program in (`git: &GitProgram` or a resolver; signature growth, no concern moved in). Not split: [2026-12-25-git-program-threading-grew-oversized-files.md](../../../../docs/dev/todo/2026-12-25-git-program-threading-grew-oversized-files.md) |
| 2026-12-26 | 563 | unchanged (563 → 563): touched by `#flat-deps` 9/15 (#1379) (arguments of calls that now take the `Fs` port). Still over budget |
| 2026-12-26 | 567 | **worse** by 4 (563 → 567): `#flat-deps` 15/15 (#1385), signature growth from passing the `Fs` port. Split deferred: under the 5-line bound this streak restores |
| 2026-12-30 | 567 → 563 | **better** by 4 in #1599 (`#flat-t4` 29): the session user's shell is the port, so the casts go. Still over budget |
| 2026-12-31 | 563 -> 565 | **worse** by 2 in #1620 (`#flat-t4` 52): the start passes the `SemanticIndexer` port on. Split deferred: under 5 lines |
| 2026-12-31 | 565 → 567 | **worse** by 2 in #1641 (`#flat-t4` 70): the start passes the answer-wait record. Split deferred: under 5 lines |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range
(`git diff --name-status -M <merge-base>..HEAD`, lines before the first `#[cfg(test)]`).

## Why it matters here

The file is one function: every start-path feature (hooks, pointers, slot files, token renewal)
lands inside `start_cli_harness_session`, so each review reads across all of them.

## What would close it

A `/code-restructuring` job that moves the start's phases into their own functions or modules
until the file is under 500 production lines; this record and the todo entry are deleted with it.
