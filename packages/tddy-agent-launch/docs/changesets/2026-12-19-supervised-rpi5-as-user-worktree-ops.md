# 2026-12-19 — CLI session worktrees cut as the OS user on supervised hosts

**Type:** Feature

`cli_session_worktree` routes `project_repo_root_for_user`,
`cut_session_home_worktree`, `announce_local_cut`, and the
`WorktreeSource::RepoPath` verification through `tddy-git::as_user_worktree`
over `OsUserShell` when the host is supervised and `os_user != daemon_user`,
instead of inspecting `repo_root` and running git in-process as the daemon
user. Sibling start paths (`svc_start_session_core`, `start_cut_branch`,
`orchestrator_start`, `start_task`, `svc_resume_session`) pass the OS user
through to the new routing. Same-user and unsupervised launches keep the
existing direct path. New `Cargo.toml` edge is workspace-internal (`tddy-git`).

Cross-package record: [2026-12-19-supervised-rpi5-as-user-worktree-ops](../../../../docs/dev/changesets/2026-12-19-supervised-rpi5-as-user-worktree-ops.md).
Package records: `tddy-git`, `tddy-session-split`, `tddy-spawn`,
`tddy-agent-launch`, `tddy-daemon`.

Covered by the `tddy-git` and `tddy-session-split` shell-backed suites.
Open measurement: `cli_session_worktree.rs` 581 → 667 production lines (1424
total; already over the 500 budget at the base) — open record
`oversized-file-cli-session-worktree.md` updated, still over budget; the split
stays deferred because dependent node `n5` shares the file.
