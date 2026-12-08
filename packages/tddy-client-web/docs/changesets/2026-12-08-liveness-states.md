# 2026-12-08 — A session whose target cannot be asked lists as unreachable, never live

**Type:** Bug Fix · `#live-truth` 3/5, PR [#1182](https://github.com/uppin/tddy-coder/pull/1182)

The regenerated `session_pb.ts` carries `SessionLiveness` and `SessionEntry.liveness = 46`, for the
drawer's liveness reading to build on (`#live-truth` 4/5).
