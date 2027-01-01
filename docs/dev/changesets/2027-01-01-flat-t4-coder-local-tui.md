# 2027-01-01 — A run is handed its terminal UI

**Type:** Refactor (#1676, `#flat-t4` 54c)

- `tddy-coder` has a port `LocalTui` (`run`, `restore_terminal`) and `LocalTuiSession`; it no longer names
  `tddy-tui`, and no longer re-exports `disable_raw_mode`.
- `tddy-coder-cli` implements it as `TerminalLocalTui` and hands it to a run in `RunEngines`, for
  `tddy-coder` and `tddy-demo`.
- A new suite, `local_tui_restores_terminal_acceptance`, fixes that an interrupted terminal UI gives
  the terminal back its mode.
- Allowlist row P84 is cut. No behaviour changes.
