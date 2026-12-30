# tddy-session-store architecture

## Overview

Session storage on disk: the workflow error type, the session-directory layout and
declarative session actions. Nothing here knows about the workflow engine, the backends or the
presenter. The session-aware layer that reads a changeset sits above it, in
[`tddy-session-actions`](../../tddy-session-actions/docs/architecture.md), and
[`tddy-core`](../../tddy-core/docs/architecture.md) re-exports this crate's modules at their old
paths with `pub use tddy_session_store::<module>::*;`.

### The interface (`api/`)

The crate's contract lives beside it in `api/`, built as its own crate `tddy_session_store_api`
(`tddy_rust_api` in Bazel, target `api:api`): the error types every layer of the workflow reports
through, the on-disk session-directory layout, and the value types a declarative session action
names in its manifest, discovery result and invocation summary. The interface holds only value
types and path shapes — no I/O, no engine — and depends on nothing but `tddy-workflow` and the
third-party crates it names. This implementation depends on the interface and re-exports it
(`pub use tddy_session_store_api::api;`), so every old path keeps resolving.

A deep module that needs only the errors, the layout or the action values depends on `api:api`,
never on this crate — that is the edge the flat-dependency rule permits. The session-directory
creators (`create_session_dir_{in,under,with_id}_on`) moved to
[`tddy-changeset`](../../tddy-changeset/docs/architecture.md), which the CLI, the daemon and the
RPC layer reach through it or through the `tddy-core` facade.

### Dependency rule

The crate's only workspace dependencies are these three. None of them depends on `tddy-core`, so
none can close a cycle:

| Crate | Why |
|---|---|
| `tddy-workflow` | `ClarificationQuestion`, for `WorkflowError`'s clarification variant, and the session artifact layout `output` writes into |
| `tddy-actions` | `session_actions::runtime` runs every manifest on the action runtime |
| `tddy-task` | the task registry those runs are tracked in |

`packages/tddy-core/tests/session_store_shape.rs` pins this. It parses the declared dependency
tables into crate names, handling dotted keys, `[dependencies.<name>]` headers, `package =` renames,
`target.*` tables and comments, and matches **exact** names against that three-crate allowlist.
Exact matching matters because a prefix match on `tddy-workflow` would also admit
`tddy-workflow-recipes`, which depends on `tddy-core`. The suite also asserts that no allowlisted
crate reaches `tddy-core`, whether directly or through another workspace crate.

### Who builds on it

- **`tddy_core::{error, output}`** are pure glob facades (`error` and the path layout of `output`
  reach through the interface; the creators of `output` come from `tddy-changeset`).
- **`tddy_session_actions::session_actions`** (reachable as `tddy_core::session_actions`)
  re-exports this crate's `session_actions` and adds `session_dir.rs`, with
  `list_actions_in_session_dir`, `invoke_action_in_session_dir_on` and `ListActionsResponse`. Those
  find the repo root through the session's `changeset.yaml` (`read_changeset_on`, matching
  `WorkflowError::ChangesetMissing`). The changeset lives in `tddy-changeset`, which depends on
  this crate's interface, so this crate cannot read it. (`tddy-session-actions` keeps its
  implementation edge — it runs the actions engine on this crate's runtime — and is one of the two
  rows left for tranche 3, with `tddy-session-catalog`.)
- **`tddy_session_actions::session_action_jobs`** (the async job runner) sits there for the same
  reason, and reaches across the crate boundary into `session_actions::runtime`. See
  [Runtime](#runtime-session_actionsruntime--dochidden-not-api).

Log targets inside the moved code still read `tddy_core::session_actions::…`. They are part of the
observable logging configuration, so existing log filters keep matching.

New code should name `tddy_session_store::…` directly.

## Modules

Every function here that touches disk takes the filesystem port (`tddy_fs_contract::Fs`) from its
caller; the crate builds no filesystem of its own.

### Atomic file writes

The single way session and daemon state reaches disk is the filesystem port's atomic write
(`tddy_fs_contract::Fs::write_atomic`; the free functions below are that write on `tddy-fs`'s
`DiskFs`). This crate takes the port from its caller and neither implements nor re-exports the
write: it has no `atomic_file` module. `std::fs::write` opens the target with
`O_TRUNC`, discarding the previous contents before the first replacement byte lands. A write that
fails part-way (`ENOSPC` mid-write, or at writeback after a short `write`) therefore leaves a
**truncated or empty** file where the state used to be. A 0-byte `.session.yaml` does not read as
"write failed". It reads as "not a session", so the daemon and `tddy-web` drop a session whose agent
process is still running and healthy.

- **write_atomic(path, contents)**: writes a **per-call** swap file beside the target
  (`.<basename>.<pid>.<uuid>.swap`), then `write_all` + `sync_all`. It carries over an existing
  target's permission bits, `rename`s over the target, then best-effort `fsync`s the directory.
  Missing parent directories are created. Any failure is cleaned up and reported with the target
  untouched. The swap file is created exclusively, so a path this call did not create is never
  opened or removed. The swap name is per-call because two concurrent writers sharing one fixed
  scratch name can publish each other's half-written bytes.
- **write_atomic_with_mode(path, contents, mode)**: the same, with the replacement's Unix
  permission bits fixed by the caller and applied when the swap file is created. `write_atomic`
  can only carry over bits that already exist, so a **first** write lands at the process umask.
  Secrets use this variant so their bytes are never on disk at a wider mode, not even briefly.
  `tddy-daemon-auth`'s signing key, `tddy-screen-sharing`'s vault and the credential vaults write
  through it, the vaults at fixed mode `0600` through the port.
  On platforms without Unix permissions it behaves as `write_atomic`.
- **write_atomic_labelled(path, contents)**: `write_atomic` with the target path folded into the
  error string, since a bare `ENOSPC` names no file.

A caller that holds a `tddy-fs` dependency names `tddy_fs::write_atomic*`. In this crate
`session_actions/runtime.rs` and `output/writer.rs` write through the port handed to them.

### Session directories (`output`)

The on-disk layout and its values are the interface's (`api/output.rs`): `SESSIONS_SUBDIR`,
`slugify_directory_name`, `plan_artifacts_root`, `default_tddy_data_dir(_for)`. The creators of a
session directory live in `tddy-changeset` (`session_dir.rs`) — a path join and a `create_dir_all`
through the port, which a caller that needs only a directory takes without this crate. What this
module still owns is the files inside the directory. Structured-response parsing and the TDD
artifact writers live in `tddy-workflow-recipes`, not here.

- **`{base}/sessions/{id}/`** (`SESSIONS_SUBDIR` = `sessions`) is the unified layout; the creators
  with that contract are `tddy-changeset`'s (`create_session_dir_with_id_on`, `…_in_on` with a
  fresh UUIDv7, `…_under_on` kept for call sites that once treated `base` as the sessions folder).
- **default_tddy_data_dir** / **default_tddy_data_dir_for(debug)** (interface): the profile-aware
  data-dir default. A debug build uses the repo-local `tmp/.tddy`, and a release build returns
  `None`, so callers resolve the per-user `$HOME/.tddy`.
- **write_session_file_on** / **read_session_file_on** (`.session`), **write_impl_session_file_on** /
  **read_impl_session_file_on** (`.impl-session`): the session's recorded backend session ids,
  written through the port's atomic write.
- **plan_artifacts_root(session_dir)**: `<session_dir>/artifacts/`, delegating to
  `tddy_workflow::session_artifacts_root`.
- **inject_cross_references_on(fs, content, session_dir, self_name)**: appends a "Related Documents"
  section linking the directory's other `.md` files.
- **slugify_directory_name**: `YYYY-MM-DD-<slug>` directory names.

The session tree itself is described in
[session-layout.md](../../../docs/ft/coder/session-layout.md).

### Session actions (`session_actions`)

Library support for declarative **`actions/*.yaml`** manifests (see
[session-actions.md](../../../docs/ft/coder/session-actions.md)). **`tddy-tools`** wires
**`list-actions`**, **`invoke-action`** and their JSON output on top of this module.

- **ActionManifest**: versioned YAML (**`serde`**, **`deny_unknown_fields`**).
  **`parse_action_manifest_file_on`** / **`parse_action_manifest_yaml`** load a single manifest.
- **list_action_summaries_on**: discovers, filters and pages manifests across two roots. The first is
  the per-repo store, **`<tddy_data_dir>/actions/<repo_key>/`**. The second is the session overlay,
  **`<session_dir>/actions/`**. Overlay entries win when both roots share a relative path, and
  manifests that fail to parse are skipped with a warning. **`derive_repo_key`** /
  **`repo_actions_root`** compute the store root.
- **ActionSummaryLister** (`api/session_actions.rs`): the port over that discovery, for a caller that
  depends on the `:api` only. **FsActionSummaryLister** implements it over the `Fs` port.
- **resolve_action_manifest_path**: resolves an action id to its manifest across the same roots.
  A mismatch surfaces as **`UnknownActionId`**, which callers map to tool exit semantics
  (**`classify_session_actions_exit_code`**).
- **validate_action_arguments_json**: compiles **`input_schema`** when present and validates the
  **`--data`** JSON (**`jsonschema`**) before any subprocess runs.
- **validate_authored_manifest**: field checks on a subagent-*authored* manifest before it is
  established as an action file: non-empty argv, a filename-safe **`id`** (letters, digits, `-` and
  `_` only) and a compilable **`input_schema`**. Both the in-jail `request_action` retry loop
  (**`tddy-tools`**) and the host-side `EstablishAction` handler (**`tddy-sandbox-app`**) call it,
  so the two cannot drift (see [no-bash-mode.md](../../../docs/ft/coder/no-bash-mode.md)).
- **`authoring`** (**`author_prompt`**, **`extract_manifest_yaml`**, **`prevalidate_manifest_yaml`**,
  **`MAX_AUTHOR_ATTEMPTS`**, **`MAX_MANIFEST_BYTES`**): the rules an authored manifest must satisfy,
  and the retry guidance returned when it does not. The rules live here, not in the crate that
  advertises `request_action` or the one that establishes it, so those two cannot drift.
- **resolve_allowlisted_path_on**: resolves **`output_path_arg`** string fields inside the canonical
  session directory, or inside the optional repo root. Traversal outside those roots fails closed.
- **ensure_action_architecture**: enforces **`architecture`** (**`native`**, or a rustc-style
  prefix match on **`std::env::consts::ARCH`**) before spawn.
- **invoke_action_core**: the whole invocation, shared by the `tddy-tools` CLI's local path and the
  `TDDY_SOCKET` relay listener. It resolves the manifest, validates arguments, checks the output
  binding and architecture, then calls **run_manifest_command**. That function runs the manifest's
  **`command`** verbatim on the action runtime, in the repo root when there is one and the session
  directory otherwise. **`finalize_invocation_record`** merges a **`summary`** object into the
  returned JSON when **`result_kind`** is **`test_summary`**.
- **parse_test_summary_from_process_output** / **`TestSummary`**: parse cargo-style
  **`test result:`** totals from combined stdout/stderr.
- **`tool_gate`** (**`SESSION_ACTION_TOOLS_ENV`** = `TDDY_SESSION_ACTION_TOOLS`,
  **`session_action_tools_enabled`**): whether this session's host actually serves the three
  session-action tools. `request_action`, `list_actions` and `invoke_action` are host round-trips
  against a session directory that exists only on the host, and **the transport cannot say whether
  they are served**. The in-jail socket carries both `tddy-sandbox-app`'s handler, which implements
  all three, and `tddy-daemon`'s, which implements none and answered
  `{"error":"unknown tool: ListActions","is_error":true}` to every call. So the **host declares
  it**, the same way it declares an available language server with `TDDY_LSP_TOOLS`. Only a host
  that routes the three somewhere that answers them sets the variable. Every other placement stays
  silent, and the tools are not advertised. The gate lives in the crate that owns session actions,
  because that is the only one both the advertiser and the implementer already name.

#### Runtime (`session_actions::runtime`) — `#[doc(hidden)]`, not API

Every manifest runs as a task, started by the injected `ActionRuntime` port
(`//packages/tddy-actions/api`; `ProcessRuntime` is the implementation) and registered through the
`Tasks` port (#1471). The program's wiring calls **`set_action_runtime`** beside `set_tasks_factory`;
running without it is **`SessionActionsError::ActionRuntimeNotInjected`**. The module holds one `TasksFactory` injected by the program's wiring
(**`set_tasks_factory`** — the daemon, the coder CLI, the tools CLI and the sandbox app each call
it at startup; the first registration wins) and one `Arc<dyn Tasks>` per canonical session
directory, so `wait` / `stop` reuse the one `start` spawned the job on. Running without an
injection is a structured **`SessionActionsError::TasksNotInjected`**, never a silent registry.
The re-exported entry points are **`action_manifest_to_spec`** and
**`run_manifest_blocking`**.

The module itself is `#[doc(hidden)] pub mod runtime`. It is public only because
`tddy_session_actions::session_action_jobs::runner` reaches it across the crate boundary.
`runner` needs `read_changeset_on`, which is why it cannot live here. That exposes seven functions,
also through the facade glob as `tddy_core::session_actions::runtime::…`:

- `set_tasks_factory`
- `session_tasks`
- `start_manifest_async`
- `schedule_async_log_mirror`
- `task_status_for_job`
- `cancel_task_on`
- `block_on`
- `write_channel_logs`

None of it is API. **`block_on` panics when called from inside a current-thread runtime**: it uses
`block_in_place` when a runtime is already current, and falls back to a private multi-thread
runtime otherwise.

## Tests

The in-module unit tests moved with the code (`output/mod.rs`, `output/writer.rs`,
`session_actions/{authoring,tool_gate}.rs`); the session-directory layout's test moved with the
creators to `tddy-changeset::session_dir`, and `tests/fs_port.rs` builds its session directory
through the port directly. The integration suite lives in `tddy-session-actions`, where
**`session_actions_acceptance`** exercises the code through that crate's `session_actions` module. The crate's dependency shape is pinned by
**`tddy-core/tests/session_store_shape.rs`**.
