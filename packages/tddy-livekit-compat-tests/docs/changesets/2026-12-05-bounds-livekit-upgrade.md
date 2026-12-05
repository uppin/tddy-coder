# 2026-12-05 — livekit 0.12.2

**Type:** Architecture Change · PR [#1151](https://github.com/uppin/tddy-coder/pull/1151) (`#bounds` 2/14)

Suite runs on livekit 0.12.2: 76 passed, 0 failed against the testkit server.
`webrtc_runtime_bounded.rs` gains `failed_joins_leave_no_session_tasks_behind` (tokio
`num_alive_tasks()` back at baseline after ICE-failed joins; a regression guard — it passed on
0.7.47 too, per the narrowed TODO entry).
