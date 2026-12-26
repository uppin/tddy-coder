# 2026-12-25 — Twelve more crates take the git program from their caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/git-program-callers` (top of stack `git-program-contract`)
**PR:** `#1377` (`#flat-deps` 7/15)
**Snapshot mode:** full

## Summary

Cuts twelve deep → deep edges of the flat-dependency allowlist to `tddy-git-exec` without changing what an unset or usable
`TDDY_GIT_BIN` does. `tddy-agent-launch`, `tddy-daemon-sandbox` (tests only), `tddy-projects`, `tddy-session-activity`,
`tddy-session-agents`, `tddy-session-files`, `tddy-session-split`, `tddy-spawn`, `tddy-tool-engine`, `tddy-work-queue`,
`tddy-workflow-recipes` and `tddy-worktree-service` no longer resolve git.

## Technical changes

- **Contract part `tddy-git-exec-contract`** gains `GitResolver` (answers which git to run each time one is needed) and
  `GIT_BIN_ENV`.
- **Shapes:** a function or constructor takes `&GitProgram` or `GitProgram`; a port that outlives one operation takes a
  `GitResolver` where the previous code resolved git only when it ran it. The workflow recipe structs
  (`TddRecipe`, `TddSmallRecipe`, `BugfixRecipe`, `ReviewRecipe`, `MergePrRecipe`) and `tddy-daemon-livekit`'s session
  rooms take the program at construction, so the recipes are no longer unit structs.
- **Callers:** `tddy-daemon` resolves once in `runtime::build`; the desktop application resolves before it forks its spawn
  worker; `tddy-session-lifecycle` (`P528`) and `tddy-daemon-rpc` (`P462`) keep their rows and resolve through
  `tddy-git-exec`.
- **Failure point:** a `TDDY_GIT_BIN` that names no executable file is refused when the daemon or the desktop application
  starts, and where a service is wired, rather than at the first git command. Best-effort paths that resolve first report
  it as they report a failed git call.
- **Tests** take a `GitProgram` over the git stub from `tddy_workspace_bins::git_stub::git_program()`. The spawn guards of
  `tddy-worktree-service`, `tddy-tool-engine` and `tddy-work-queue` also match `.command()` / `.tokio_command()`.
  `session_github_token_vault_unlock_acceptance` bounds the mid-session wait to (599 s, 600 s]: the wait is what is left of
  a wall-clock expiry, so an exact 600 s failed about one run in twenty.
- **Rows deleted:** `P419`, `P492`, `P517`, `P519`, `P524`, `P534`, `P548`, `P560`, `P570`, `P574`, `P576`, `T63`, from
  `tools/flat-dependencies/allowlist.json` and `MAY_STAY`.
- **Restructuring** (to stay under 500 production lines): `tddy-work-queue/src/git_ops.rs` (502 → 418) hands the
  half-applied merge and rebase state to `git_ops/half_applied.rs`, and `tddy-daemon-rpc/src/code_navigation.rs`
  (501 → 462) hands reaching the index daemon to `code_navigation/index_channel.rs`.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 540 | 529 |
| `T` rows | 54 | 53 |
| `P` rows into `tddy-git-exec` | 15 | 4 |

## Left open

`P439` (`tddy-index-daemon`) and `P541` (`tddy-session-sync`) stay: each is its own program, so nothing above it can
resolve git. Both need their binaries moved into wiring parts. `P462` and `P528` wait for the `#bazel-rust-3` stack. The
files that were already over the file-length budget and grew by the new argument are listed in
[the backlog](../todo/2026-12-25-git-program-threading-grew-oversized-files.md).
