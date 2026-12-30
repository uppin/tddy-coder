# 2026-12-30 — Session actions through a registered engine

**Type:** Refactor

`list-actions` and `invoke-action` are answered through the `SessionActionEngine` registered with `register_session_action_engine`; with none, both are refused. `ToolcallRpcService` takes no filesystem, and the crate drops its `tddy-session-actions` edge. PR #1606 (`#flat-t4` 57).
