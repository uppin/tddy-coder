# 2026-12-11 — The quit runs off the UI thread and reports what it is stopping

**Type:** Feature
**PR:** [#1199](https://github.com/uppin/tddy-coder/pull/1199) (`#hard-stop` 5/5)

`src-tauri/src/quit_flow.rs` (new): `QuitFlow`, the pure state machine of what each quit request
does (`Idle` → `Stopping` → `Exiting`), `ShutdownProgress` / `ShutdownTaskRow`, and `drive_quit`
against `DaemonSessionHost` with a `Notify` for Force quit and a progress callback. `daemon_host`:
`stop_daemon` no longer blocks the UI thread — the first `ExitRequested` is held and the quit
spawned, `code: Some(_)` let through, `tddy_force_quit` registered, SIGTERM routed through the
same `request_quit` entry, and the `Exit` path only aborts runtime tasks. Full doc:
[quit.md](../quit.md).
