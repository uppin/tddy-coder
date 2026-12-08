# 2026-12-08 — A session whose target cannot be asked lists as unreachable, never live

**Type:** Bug Fix · `#live-truth` 3/5, PR [#1182](https://github.com/uppin/tddy-coder/pull/1182)

`SessionEntry` carries `liveness` (`SessionLiveness`: `Live`, `Unreachable`, `WasLive`, `Stopped`),
which `list_sessions_in_dir` derives from what the daemon holds and what the session's directory
records of its agent's run: held live → `Live`; held while unreachable → `Unreachable`; nothing
holds it and the agent-run record says running → `WasLive`; otherwise `Stopped`. `is_active` is true
exactly for `Live`. The branch-ownership port (`DaemonSessionListing`) maps a session claim's
`is_active` off `may_be_running`, so an unreachable holder's branch is not free for a start to take.
