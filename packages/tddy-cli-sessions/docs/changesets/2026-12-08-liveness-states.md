# 2026-12-08 — A session whose target cannot be asked lists as unreachable, never live

**Type:** Bug Fix · `#live-truth` 3/5, PR [#1182](https://github.com/uppin/tddy-coder/pull/1182)

`DetachWatchers` keeps two holds: `held` — the watcher's last probe found the agent's tmux session
alive — and `unreachable` — it cannot ask the location, and the hold is never released back into
live (`#live-truth` 3/5 supersedes the grace-release). A watcher starts in the unreachable state,
moves to `held` on the first alive probe, and a gone probe ends the agent as before;
`stop_session_unheld` releases both. `CliSessionManager::unreachable_agent_sessions()` lists the
unreachable holds. `WatchBackoff` carries the probe cadence alone — its grace state is gone, and
`with_detach_watch_backoff` accepts the grace argument without using it.
