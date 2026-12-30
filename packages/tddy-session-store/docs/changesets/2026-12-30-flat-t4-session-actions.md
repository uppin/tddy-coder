# 2026-12-30 — The session-action engine leaves the store

**Type:** Refactor

`session_actions` is `tddy-session-actions`. This crate keeps session files and the workflow error type, and drops its `tddy-actions` and `tddy-task` edges. Its `api` gains the port `SessionActionEngine`. PR #1606 (`#flat-t4` 57).
