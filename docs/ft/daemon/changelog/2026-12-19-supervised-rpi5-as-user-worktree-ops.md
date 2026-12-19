# 2026-12-19 — Supervised hosts cut worktrees and place child logs as the OS user

- Starting a session on a supervised host now checks the project repository,
  fetches, cuts or reuses its worktree, pushes a new branch, and reads
  HEAD/branch as the session's OS user through the supervisor, so a `0700`
  home directory and the user's own ssh-agent no longer block session start.
- Cross-user `tddy-coder` child log config and streams are written under
  `<tddy_data_dir>/sessions/<session_id>/logs/` instead of inside the user's
  repository. Same-user and unsupervised hosts keep the previous in-process
  behaviour.
