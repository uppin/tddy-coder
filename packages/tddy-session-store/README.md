# tddy-session-store

Session storage on disk: session directories and the workflow error type. Its interface also holds
the values and ports of declarative session actions; the engine over them is
[`tddy-session-actions`](../tddy-session-actions/README.md).

This code used to live in `tddy-core`. It **does not know about the workflow engine, backends or
the presenter**, and must not start to. Its only workspace dependencies are:

| Crate | Why |
|---|---|
| `tddy-workflow` | `ClarificationQuestion` for `WorkflowError`'s clarification variant, and the session artifact layout `output` writes into |
| `tddy-fs` | the filesystem port every disk read and write goes through |

Neither depends on `tddy-core`, so none can close a cycle.
`packages/tddy-core/tests/session_store_shape.rs` asserts against any other workspace dependency.

## Module layout

| Module | Owns |
|---|---|
| `api` | the crate's interface, built as the `tddy_session_store_api` crate (`api/` beside `src/`): the error types (`BackendError`, `ParseError`, `WorkflowError`), the on-disk session-directory layout (`SESSIONS_SUBDIR`, `slugify_directory_name`, `plan_artifacts_root`, `default_tddy_data_dir(_for)`) and the session-action value types (`ActionManifest`, `ActionSummary`, `ActionListResult`, `DiscoveryQuery`, `ListActionsResponse`, `TestSummary`, `SessionActionsError`, `classify_session_actions_exit_code`), ports (`ActionSummaryLister`, `SessionActionEngine`, `SessionDirActions`) and the host's claim to serve the session-action tools (`session_action_tools_enabled`) |
| `error` | re-export of the interface's error types, at the old path |
| `output` | session file reads and writes and cross-reference injection through the port; the path layout it names is the interface's, and the session-directory creators live in [`tddy-changeset`](../tddy-changeset/README.md) now |

The interface holds only value types, port traits and path shapes — no I/O, no engine. Crates that
need only the errors, the layout or the action surface depend on `api:api` in Bazel and never link
this implementation.

Details per module: [docs/architecture.md](docs/architecture.md).

## Who re-exports it

`tddy_core::{error, output}` are glob facades over this crate (through its interface for `error`
and the path layout of `output`; the session-directory creators of `output` come from
`tddy-changeset`).

Write new code against `tddy_session_store` directly.
