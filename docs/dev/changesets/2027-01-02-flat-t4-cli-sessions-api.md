# 2027-01-02 — a split session is given its main terminals

**Type:** Refactor (#1745, `#flat-t4` 71)

- `tddy-cli-sessions` has an interface, `tddy-cli-sessions/api`: `MainTerminals` (spawn and record a session's main
  terminal), `SessionTerminal` (watch it), `RenderedMain` and `ExitHook`. `CliSessionManager` and `PtyHandle`
  implement the ports.
- `tddy-session-split` names the interface only; `SplitSessions.main_terminals` replaces `cli_manager`. Allowlist row
  P317 is cut. P282 (`tddy-session-lifecycle` → `tddy-cli-sessions`) stays.
- `ExitHook` is `tddy_cli_sessions::api::ExitHook`; it is no longer in `cli_session_manager`.
- The argv, environment, recording, startup watch, messages and statuses are unchanged.

To spawn a main terminal from another module, take `Arc<dyn MainTerminals>` and have the wiring hand in the manager.
