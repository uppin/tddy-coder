# 2027-01-02 — The terminal service and the recipes are handed in

**Type:** Refactor

- `RpcSurfaces` gains `terminals(SessionTerminals)`; `session_service_entries` and `coder_terminal_session_entry` take
  the surfaces.
- `CoderTerminalRoster` is no longer a `tddy_terminal_rpc::TerminalRoster`: it is asked for an `AskedTerminal`.
- `RunGit` takes the recipes and the goal reports.
- `build_remote_allowlist` is defined in `remote.rs`.

Cross-package: [2027-01-02-flat-t4-coder-terminal-recipes.md](../../../../docs/dev/changesets/2027-01-02-flat-t4-coder-terminal-recipes.md).
