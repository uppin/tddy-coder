# 2026-12-28 — The hook-status vocabulary moved to the session-activity `rules`, re-exported here

**Type:** Refactor

`#flat-ports` 8/16 ([#1478](https://github.com/uppin/tddy-coder/pull/1478)). `session_activity`
— the hook-status vocabulary and its event-to-status mapping — now lives in
`tddy_session_activity_rules::hook_status` (a pure library part), and this crate re-exports it at
its old module path, so every status ask keeps its spelling. The code moved with `git mv`; its
tests run in place in the rules part, assertions unchanged.
