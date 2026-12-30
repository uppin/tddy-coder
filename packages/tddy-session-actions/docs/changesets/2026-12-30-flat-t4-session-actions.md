# 2026-12-30 — The session-action engine

**Type:** Refactor

The engine of declarative session actions, with its in-module tests, is `session_actions` here, over the values of `tddy-session-store`'s `:api`. `FsSessionActionEngine` implements `SessionActionEngine`. The relay's `list-actions` / `invoke-action` suite is in `whole/wiring-tests`. PR #1606 (`#flat-t4` 57).
