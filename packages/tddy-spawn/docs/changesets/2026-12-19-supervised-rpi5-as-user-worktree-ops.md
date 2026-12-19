# 2026-12-19 — Cross-user child log config under tddy_data_dir

**Type:** Feature

`spawner::child_logs_base_dir(tddy_data_dir, repo_path, session_id, same_user)`
returns `<repo_path>/tmp/logs` for same-user spawns and
`<tddy_data_dir>/sessions/<session_id>/logs` (via `unified_session_dir_path`)
for cross-user supervised spawns, so `create_child_log_config_and_streams`
never writes `<session_id>.yaml` or child log streams inside `os_user`'s
repository, where the unprivileged daemon has no write permission. Same-user
and unsupervised spawns keep the previous repository-local path.

Cross-package record: [2026-12-19-supervised-rpi5-as-user-worktree-ops](../../../../docs/dev/changesets/2026-12-19-supervised-rpi5-as-user-worktree-ops.md).
Package records: `tddy-git`, `tddy-session-split`, `tddy-spawn`,
`tddy-agent-launch`, `tddy-daemon`.

Covered by `tests/cross_user_child_logs.rs` (cross-user config under
`tddy_data_dir`, `<repo_path>/tmp/logs` untouched) and `child_logs_base_dir`
unit tests. Open measurement: `spawner.rs` is 1855 total lines (pre-existing,
grown by this node); `tddy-spawn` keeps no `docs/code-issues/` records, so none
is filed here.
