# 2026-12-28 — The session hook maps and decides through the session-activity `api` and `rules`

**Type:** Refactor

`#flat-ports` 8/16 ([#1478](https://github.com/uppin/tddy-coder/pull/1478)). `session-hook`'s
status mapping, agent-activity mapping and permission decision now come from
`tddy_session_activity_api::api::hook_request` / `hook_decision`, and the Antigravity guard from
`tddy_session_activity_rules::antigravity_guard` — one mapping shared with a target session's
hook-log follower, reached without an edge onto the activity implementation. No behaviour change.
