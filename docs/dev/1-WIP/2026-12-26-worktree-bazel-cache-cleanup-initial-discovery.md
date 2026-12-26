# Initial discovery: worktree Bazel cache cleanup

## Combined conclusions

- **The host that filled its disk runs no daemon.** `coder-mantasi-remote-loop` is a session target: no
  `tddy-daemon` process, and `tddy-tools` there is a bash shim. A daemon timer cannot reach it; only the
  daemon's `RemoteShell` and scripts run there.
- Every worktree removal ends in one of six functions: `worktrees::{remove_worktree_under_repo,
  force_remove_worktree_under_repo, clean_worktree_under_repo}` in process, and `target_worktrees::
  {force_remove_worktree_via_shell, remove_session_worktree_via_shell, clean_target_worktree}` through a
  shell. The one exception is the `remove_dir_all` fallback in
  `tddy-session-activity/src/session_deletion/worktree_cleanup.rs`.
- Streak skills remove worktrees with plain `git worktree remove`, past all of these.

## Exploration 1: Bazel 9.x on disk (Linux)

- `~/.cache/bazel/_bazel_<user>/<md5>/DO_NOT_BUILD_HERE` holds the workspace path with no newline.
  `cache/` and `install/` beside the output bases hold no such file.
- `server/server.pid.txt` names the server; its command line carries `--output_base=<dir>` and
  `--max_idle_secs=10800`.
- `install/build-label.txt` names the Bazel version, so bazelisk can be told to run that one.
- Output bases hold directories without owner write permission (`*.out_dir`, `*.cargo_runfiles`), so a
  plain recursive delete fails on them.
- Disk cache: `ac/`, `cas/`, `gc/lock`, `tmp/`.

## Exploration 2: `bazel shutdown`, in a scratch workspace

`bazel --output_base=<dir> --noblock_for_lock shutdown`, run from `/`:

| Server | Result |
|---|---|
| building | exit 9, "the lock is held"; the build finished normally |
| idle, workspace deleted | exit 0, the server is gone |
| none | exit 0, nothing left running |

## Exploration 3: how fast the disk cache grows

With a guard trimming to the last 10 minutes below 40 GB free, all 72 GB in the cache were under an hour
old. For four minutes the guard freed nothing, because output bases held the space.
