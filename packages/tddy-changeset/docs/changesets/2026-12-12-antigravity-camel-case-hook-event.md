# 2026-12-12 — CamelCase HookEvent aliases for Antigravity protojson

**Type:** Feature

`#agy-orchestrator` 1/4 ([#1213](https://github.com/uppin/tddy-coder/pull/1213)).

- Added serde aliases (`hookEventName`, `conversationId`, `notificationType`, `toolName`, `toolInput`) on `HookEvent` in `session_activity.rs` so Antigravity camelCase hook payloads deserialize alongside snake_case Claude and Cursor payloads.

See [architecture.md](../architecture.md) and the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-hooks-and-activity.md).
