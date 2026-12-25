# 2026-12-25 — The lowest seven crates take the git program from their caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/git-program-contract` (bottom of stack `git-program-contract`)
**PR:** `#1372` (`#flat-deps` 2/15)
**Snapshot mode:** full

## Summary

Cuts seven deep → deep edges of the flat-dependency allowlist to `tddy-git-exec` without changing what an unset or usable
`TDDY_GIT_BIN` does. `tddy-git`, `tddy-session-worktree`, `tddy-sandbox`, `tddy-subagent-worktree`, `tddy-zed-extensions`,
`tddy-agent-backend` and `tddy-presenter` no longer resolve git: a function takes `git: &GitProgram` as its first argument (by
value where it moves to another thread or into a struct), and a long-lived value takes it in its constructor.

## Technical changes

- **Contract part `tddy-git-exec-contract`** (class `contract`): `GitProgram`, the resolved executable path, with `command()`
  and `tokio_command()` (feature `tokio`). It reads no environment and checks no file. `tddy-git-exec` keeps the one resolver
  and adds `resolved_git_program()`.
- **Callers** that keep a `tddy-git-exec` row resolve with `resolved_git_program()` where they call in. Deep callers without a
  row take the value from their wiring: `tddy_coder::run_main(git, args, host)` (resolved by `tddy-coder-cli` and
  `tddy-demo`), `TelegramWorkflowSpawn.git` (resolved by the daemon's Telegram wiring) and `dial_and_bridge*` of
  `tddy-daemon-sandbox` (resolved by `tddy-agent-launch`).
- **Tests** take a `GitProgram` over the git stub from `tddy_workspace_bins::git_stub::git_program()`.
- **Failure point:** a `TDDY_GIT_BIN` that names no executable file is refused where the value is resolved. The daemon's
  Telegram wiring logs a warning and leaves inbound session control off.
- **Rows deleted:** `P415`, `P471`, `P495`, `P545`, `P551`, `P579`, `T64`, from `tools/flat-dependencies/allowlist.json` and
  `MAY_STAY`.
- **Restructuring** (engine-driven, to stay under 500 production lines):
  `tddy-subagent-worktree/src/worktree.rs` hands the 3-way apply to `worktree/apply.rs`, and
  `tddy-sandbox/src/context_manifest/walk.rs` hands link resolution to `context_manifest/walk/resolve.rs`.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 592 | 586 |
| `T` rows | 69 | 68 |
| `P` rows into `tddy-git-exec` | 21 | 15 |

## Left open

`P439` (`tddy-index-daemon` → `tddy-git-exec`) stays: the daemon is its own program, so nothing above it can resolve git. It
needs the binary moved into a wiring part, together with `P541`. The files that were already over the file-length budget and
grew by the new argument are listed in [the backlog](../todo/2026-12-25-git-program-threading-grew-oversized-files.md).
