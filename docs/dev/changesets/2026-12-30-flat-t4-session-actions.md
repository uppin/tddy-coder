# 2026-12-30 — The session-action engine in its own crate, behind a port for the relay

**Type:** Refactor

PR #1606 (`#flat-t4` 57) cuts the allowlist rows `P371` (`tddy-toolcall` -> `tddy-session-actions`) and
`P514` (`tddy-session-actions` -> `tddy-session-store`).

- The session-action engine (parsing, discovery, validation, authoring rules, invocation, the runtime
  slots) is `tddy-session-actions`. `tddy-session-store` keeps session files and its `api`.
- `tddy-session-store/api` holds the port `SessionActionEngine`, a subtrait of `ActionSummaryLister`.
  `FsSessionActionEngine` implements both.
- `tddy-toolcall` answers `list-actions` and `invoke-action` through the engine registered with
  `register_session_action_engine`. `tddy-coder` (and `tddy-demo`) and `tddy-daemon` (which the
  desktop app embeds) register one. A relay without one refuses both verbs and names that call.
- `ToolcallRpcService` takes no filesystem.
- The relay's `list-actions` / `invoke-action` suite runs over the real engine in
  `tddy-session-actions/whole/wiring-tests`.

## Decisions

- The engine moves up to `tddy-session-actions`, not the jobs and the pipeline down to the store: only
  tests-only parts name the store's engine, so no deep module needs a new edge.
- The values and the port are in `tddy-session-store/api`; a `tddy-session-actions/api` would cut no row.
- The relay takes the engine from a process-wide slot in `tddy-toolcall`'s implementation, as it does for
  the build, LSP and restructure executors. A handler per listener would go through two functions of 10
  and 11 parameters and their callers.
- `tddy-coder` names the engine through `tddy-core`: a direct edge would be a new row.

Durable reference: [`tddy-session-actions` architecture](../../../packages/tddy-session-actions/docs/architecture.md),
[`session-actions.md`](../../ft/coder/session-actions.md).
