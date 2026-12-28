# tddy-session-store

Session storage on disk: session directories, the workflow error type, and
declarative session actions (YAML manifests, validation, invocation on the action runtime).

This code used to live in `tddy-core`. It **does not know about the workflow engine, backends or
the presenter**, and must not start to. Its only workspace dependencies are:

| Crate | Why |
|---|---|
| `tddy-workflow` | `ClarificationQuestion` for `WorkflowError`'s clarification variant, and the session artifact layout `output` writes into |
| `tddy-actions` | `session_actions/runtime.rs` runs every manifest on the action runtime |
| `tddy-task` | the task registry those runs are tracked in |

None of the three depends on `tddy-core`, so none can close a cycle.
`packages/tddy-core/tests/session_store_shape.rs` asserts against any other workspace dependency.

## Module layout

| Module | Owns |
|---|---|
| `api` | the crate's interface, built as the `tddy_session_store_api` crate (`api/` beside `src/`): the error types (`BackendError`, `ParseError`, `WorkflowError`), the on-disk session-directory layout (`SESSIONS_SUBDIR`, `slugify_directory_name`, `plan_artifacts_root`, `default_tddy_data_dir(_for)`) and the session-action value types (`ActionManifest`, `ActionSummary`, `ActionListResult`, `DiscoveryQuery`, `TestSummary`, `SessionActionsError`, `classify_session_actions_exit_code`) |
| `error` | re-export of the interface's error types, at the old path |
| `output` | session file reads and writes and cross-reference injection through the port; the path layout it names is the interface's, and the session-directory creators live in [`tddy-changeset`](../tddy-changeset/README.md) now |
| `session_actions` | the engine over the interface's values: parsing, validation (`jsonschema`), discovery and listing, invocation on the action runtime, test-summary extraction |

The interface holds only value types and path shapes — no I/O, no engine. Crates that need only
the errors, the layout or the action values depend on `api:api` in Bazel and never link this
implementation; seven deep modules reached it that way in `#flat-api` 4/9 (#1459).

Details per module, including why `session_actions::runtime` is `#[doc(hidden)] pub`:
[docs/architecture.md](docs/architecture.md).

## Who re-exports it

`tddy_core::{error, output}` are glob facades over this crate (through its interface for `error`
and the path layout of `output`; the session-directory creators of `output` come from
`tddy-changeset` now), and
`tddy_session_actions::session_actions` re-exports this crate's `session_actions` and adds
`list_actions_in_session_dir` and `invoke_action_in_session_dir_on`, which find the repo root through
the session's `changeset.yaml` (`read_changeset_on`). `tddy_core::session_actions` resolves to that
module. **No public path changed.** The changeset lives in `tddy-changeset`, which depends on this
crate's interface, so the code that reads it sits above both.

Log targets still read `tddy_core::session_actions::…`. They are part of the observable logging
configuration, so the moves left them unchanged.

Write new code against `tddy_session_store` directly.
