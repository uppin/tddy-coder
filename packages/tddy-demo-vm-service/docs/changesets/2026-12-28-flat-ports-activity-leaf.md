# 2026-12-28 — The demo VM takes a session's base from its configured data root

**Type:** Refactor

`#flat-ports` 8/16 ([#1478](https://github.com/uppin/tddy-coder/pull/1478)).
`DemoVmState`'s sessions-base lookup no longer goes through
`tddy_session_activity::user_sessions_path::sessions_base_for_user`. It always passed the
configured data root, `Some(&self.tddy_data_dir)`, and the resolver answers a configured root as
itself, so the handler now names `self.tddy_data_dir` directly. The demo VM service takes no
session-activity edge and no edge to the kernel's implementation. No behaviour change; the OS-user
mapping check still refuses an unmapped GitHub user.
