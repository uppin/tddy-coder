# 2026-12-19 — Shell-backed local-repository worktree operations

**Type:** Feature

New `as_user_worktree` module: `RemoteShell`-backed equivalents of the local
git worktree operations on an existing `repo_root` — repo existence check,
default base-ref resolution, `git fetch`, existing-worktree lookup
(`git worktree list --porcelain`), `git worktree add` (new branch with
collision retry, existing branch, detached home worktree), `git push -u`, and
HEAD/branch reading. Every command runs through the injected shell (in
production `OsUserShell`, so it executes as the session's OS user on supervised
hosts); paths and refs are POSIX single-quoted, network operations set
`GIT_TERMINAL_PROMPT=0`, and git stderr is preserved verbatim in errors. The
daemon itself never touches `os_user`'s repository in-process.

Cross-package record: [2026-12-19-supervised-rpi5-as-user-worktree-ops](../../../../docs/dev/changesets/2026-12-19-supervised-rpi5-as-user-worktree-ops.md).
Package records: `tddy-git`, `tddy-session-split`, `tddy-spawn`,
`tddy-agent-launch`, `tddy-daemon`.

Covered by `tests/as_user_worktree.rs` (lifecycle against a real temporary
repo through a local `/bin/sh` `RemoteShell`) and unit tests for shell quoting,
the porcelain parser, and the collision-suffix loop. New module is 420
production lines (463 total), under the 500 budget.
