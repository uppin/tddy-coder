# 2026-12-25 — Eleven more crates take the filesystem port from their caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/fs-agent-backend-crates` (stack `fs-contract`, 5 of 10)
**PR:** `#1380` (`#flat-deps` 10/15)
**Snapshot mode:** full

## Summary

Cuts eleven deep → deep edges to `tddy-fs` without changing behaviour. `tddy-agent-backend`,
`tddy-coding-agent-specs`, `tddy-workflow-engine`, `tddy-presenter`, `tddy-sandbox-recipes`, `tddy-service`,
`tddy-github`, `tddy-livekit`, `tddy-projects`, `tddy-session-sync` and `tddy-lsp-executor` depend on
`tddy-fs-contract` (their tests on `tddy-fs-testing`) and build no filesystem: the caller passes the port. The
`tddy-index-daemon` library does the same; the crate keeps its row (`P477`) for its own binary. The port is described
in [`filesystem-port.md`](../../../packages/tddy-fs/docs/filesystem-port.md).

## Technical changes

- **The `DiskFs`-building convenience forms are deleted** and the `_on` forms stay under their names (the project
  registry, ACP replay, session pointer, tool wrapper, Codex sign-in, …). Functions with no `_on` form take the port as
  a parameter; long-lived types take `Arc<dyn Fs>` in their constructor.
- `WorkflowEngine::new`, `TddyLspExecutor::new`, `RpcTrafficCollector::wrap` and the `with_fs` variants of
  `Presenter`, `WorkspaceIndex`, `SpecHeadlessBackend` and `IndexLspExecutor` are folded into one form that takes the
  port.
- `tddy-livekit`: a watched path is `Option<Watched { fs, path }>`, so no participant constructor gains a parameter and
  a participant that watches nothing needs no filesystem.
- `tddy-index-daemon`: `CodeIndexPorts` has an `fs` field; `serves_workspace`, `languages_served_at`,
  `host_supports*` and `WorkspaceIndex::new` take the port.
- Callers that keep a `tddy-fs` row pass `DiskFs` until their own node. `tddy-tui-testkit` and `tddy-app-debug` take
  `tddy-fs-testing` as a dev-dependency.
- **New modules**, so that no file over the length budget grows by more than five lines:
  `presenter/post_workflow_rounds.rs`, `tddy-coder/src/livekit_terminal.rs`,
  `tddy-session-agents/src/conversation_update_frames.rs` and
  `telegram_session_control/project_refs.rs`. `tddy-coding-subagent`'s `disk()` helper moved to `launcher.rs`, which
  keeps `session.rs` under 500. Public paths are unchanged.
- **Rows deleted:** `P414`, `P447`, `P472`, `P480`, `P483`, `P489`, `P491`, `P503`, `P512`, `P540`, `P571`, from
  `tools/flat-dependencies/allowlist.json` and `MAY_STAY`.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 561 | 550 |
| `T` rows | 68 | 68 |
| Deep fan-in of `tddy-fs` | 43 | 32 |

| File (production lines) | Before | With the port | After |
| --- | --- | --- | --- |
| `presenter/workflow_runner.rs` | 1,052 | 1,068 | 987 |
| `tddy-coder/src/run.rs` | 2,382 | 2,391 | 2,326 |
| `tddy-session-agents/src/conversation_recorder.rs` | 512 | 519 | 432 |
| `telegram_session_control/pickers.rs` | 637 | 651 | 634 |
| `tddy-coding-subagent/src/session.rs` | 491 | 500 | 496 |

`conversation_recorder.rs` is under the budget, which closes its `oversized-file` record (502 at detection, 432 now).

## Left open

- `P477`: `tddy-index-daemon`'s binary holds `DiskFs`. Its row goes when the program moves into a wiring part.
- Files over the budget that grew by five lines or fewer:
  [the backlog](../todo/2026-12-26-fs-port-threading-agent-backend-crates-oversized-files.md).
