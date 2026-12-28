# 2026-12-28 — The demo VM resolves a session's base from the kernel, not the activity handling

**Type:** Refactor

`#flat-ports` 8/16 ([#1478](https://github.com/uppin/tddy-coder/pull/1478)).
`DemoVmState`'s `sessions_base_for_user` lookup moved from
`tddy_session_activity::user_sessions_path` to `tddy_daemon_kernel::user_paths` — the item was a
re-export of the kernel's own function, so the demo VM service now names where it is defined and
takes no session-activity edge. No behaviour change.
