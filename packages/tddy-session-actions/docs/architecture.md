# tddy-session-actions architecture

## Overview

Session actions run against **one session**: listing and invoking them from a session directory,
the background jobs that run them, and the pipeline that validates and chains their results. The
engine of the declarative action store is here too. Reading a session's `changeset.yaml` goes
through the changeset store's [`:api`](../../tddy-changeset/docs/architecture.md). The action values
and ports are the [session store's `:api`](../../tddy-session-store/docs/architecture.md).

Workspace dependencies: the changeset store's `:api`, the session store's `:api`, `tddy-actions`'
`:api` (the action runtime port), `tddy-task`'s `:api` (the task ports and `TaskStatus`) and the
filesystem port. `jsonschema` validates action arguments and pipeline transforms.

`tddy-core` re-exports this crate whole (`pub use tddy_session_actions::*;`), so every `tddy_core::{session_actions, session_action_jobs, session_action_pipeline}::…` path consumers name resolves unchanged. New code should name `tddy_session_actions` directly.
Log targets keep their `tddy_core::session_actions::…`, `tddy_core::session_action_jobs` and
`tddy_core::session_action_pipeline` names, so existing log filters keep matching.

## Session actions (`session_actions`)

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
- **ActionSummaryLister** / **SessionActionEngine** (the session store's interface,
  `api/session_actions.rs`): the ports over discovery and invocation, for a caller that depends on
  the `:api` only. **FsActionSummaryLister** implements the first and **FsSessionActionEngine**
  both, over the `Fs` port. The programs that host a tool-call relay (`tddy-coder` and
  `tddy-daemon`) register an `FsSessionActionEngine` with `register_session_action_engine`.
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
- **`authoring`** (**`prevalidate_manifest_yaml`**, **`MAX_MANIFEST_BYTES`**): the rules an authored
  manifest must satisfy. The rules live here, not in the crate that advertises `request_action` or
  the one that establishes it, so those two cannot drift. The authoring prompt and the extraction of
  the manifest from a model's answer are `tddy-tools`' (`action_authoring`), their only caller.
- **resolve_allowlisted_path_on**: resolves **`output_path_arg`** string fields inside the canonical
  session directory, or inside the optional repo root. Traversal outside those roots fails closed.
- **ensure_action_architecture**: enforces **`architecture`** (**`native`**, or a rustc-style
  prefix match on **`std::env::consts::ARCH`**) before spawn.
- **invoke_action_core**: the whole invocation, shared by the `tddy-tools` CLI's local path and, through
  **FsSessionActionEngine**, the `TDDY_SOCKET` relay listener. It resolves the manifest, validates arguments, checks the output
  binding and architecture, then calls **run_manifest_command**. That function runs the manifest's
  **`command`** verbatim on the action runtime, in the repo root when there is one and the session
  directory otherwise. **`finalize_invocation_record`** merges a **`summary`** object into the
  returned JSON when **`result_kind`** is **`test_summary`**.
- **parse_test_summary_from_process_output** / **`TestSummary`**: parse cargo-style
  **`test result:`** totals from combined stdout/stderr.
- **`SESSION_ACTION_TOOLS_ENV`** = `TDDY_SESSION_ACTION_TOOLS`,
  **`session_action_tools_enabled`** (defined in `tddy-session-store`'s `api::session_action_gate`,
  named here too): whether this session's host actually serves the three
  session-action tools. `request_action`, `list_actions` and `invoke_action` are host round-trips
  against a session directory that exists only on the host, and **the transport cannot say whether
  they are served**. The in-jail socket carries both `tddy-sandbox-app`'s handler, which implements
  all three, and `tddy-daemon`'s, which implements none and answered
  `{"error":"unknown tool: ListActions","is_error":true}` to every call. So the **host declares
  it**, the same way it declares an available language server with `TDDY_LSP_TOOLS`. Only a host
  that routes the three somewhere that answers them sets the variable. Every other placement stays
  silent, and the tools are not advertised. The gate lives in the session-action interface, which the
  advertiser and the implementer both name.

### Runtime (`session_actions::runtime`) — `#[doc(hidden)]`, not API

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

The module itself is `#[doc(hidden)] pub mod runtime`. `session_action_jobs::runner` calls it, and `tddy_core` re-exports it. It exposes these functions,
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

### Listing and invoking from a session directory

- **`session_dir`**: **`list_actions_in_session_dir`**,
  **`invoke_action_in_session_dir_on`** list and invoke a session's actions from a session
  directory alone; **`FsSessionActionEngine`** serves them, with the manifest prevalidation, as the
  **`SessionDirActions`** port (`tddy-session-store`'s `:api`, beside **`ListActionsResponse`**). They take the repo root from the session's
  `changeset.yaml` through **`read_changeset_on`** (matching **`WorkflowError::ChangesetMissing`**),
  and the action store from the tddy data directory. The result has the same JSON shape a relayed
  `list-actions` answers with. `tddy_tools::session_actions_cli` wraps the port in the CLI's argument
  parsing, stdout and exit codes. Logs go under **`tddy_core::session_actions::session_dir`**.
- **Tests**: **`session_actions_acceptance`** and **`fs_port`** here, the in-module tests of
  `authoring`, and in `whole/wiring-tests` **`run_manifest_command_acceptance`**
  and **`toolcall_stdio_relay_list_invoke_action_acceptance`** (the relay over the real engine).

## Session action jobs (`session_action_jobs/`)

- **Purpose**: Optional **non-blocking** runs of the same declarative **`actions/*.yaml`** manifests, keyed by a **`job_id`**, with filesystem **stdout** / **stderr** capture paths and **`wait` / `stop`** operations. Shares manifest resolution (**`resolve_action_manifest_path`**), argument validation, **`repo_path`** / **`output_path_arg`** checks, and **`ensure_action_architecture`** with the synchronous **`invoke-action`** path. See [session-actions.md](../../../docs/ft/coder/session-actions.md) (**Session action jobs** section).
- **On-disk layout**: **`<session_dir>/session_action_jobs/jobs/<job_id>/`** holds **`job.json`**, **`stdout.log`**, **`stderr.log`**. **`SessionActionJobRegistry::load`** creates **`<session_dir>/session_action_jobs/`** and **`jobs/`**.
- **invoke_session_action**: With **`async_start: false`**, blocks until the subprocess exits and returns the same structured record shape as **`invoke-action`** (including **`test_summary`** when configured). With **`async_start: true`**, admits the job, creates log files before return, spawns the manifest command in a new process group on Unix, assigns a version-7 **UUID** as **`job_id`**, and returns **`running`** status plus absolute capture paths.
- **wait_session_action_job**: Polls subprocess exit via **`waitpid`** (**`WNOHANG`**) while **`job.json`** reflects **`running`**; **`timeout_ms: None`** or **`0`** means unbounded wait; a positive bound yields **`TimedOut { still_running }`** when the deadline elapses first.
- **stop_session_action_job**: Sends **`SIGKILL`** to the process group on Unix, reaps the child, persists **`cancelled`** state, returns **`UnknownJob`** when the job directory is absent, and **`AlreadyFinished`** when the job is already terminal. **`stable_code`** on **`SessionActionJobsError::UnknownJob`** is **`unknown_job`**.
- **Platform notes**: Async **`wait` / `stop` / `reap`** use **`libc`** on Unix targets; non-Unix builds surface **`JobState`** errors for those entry points.
- **Runtime access**: the runner drives manifests through [`session_actions::runtime`](#runtime-session_actionsruntime--dochidden-not-api) (`block_on`, `write_channel_logs`, the per-session task registry).
- **Tests**: **`toolcall_jobs`** (this crate), **`session_action_jobs_acceptance`** (tddy-tools).

## Session action pipeline (`session_action_pipeline`)

- **Purpose**: Helpers for env merge (override precedence), canonical **`args`/`env`** JSON value, glob resolution relative to a base path, channel manifests (**`stdout`**, **`stderr`**, **`logs`**), optional **input mapper** and **output transform** subprocesses with JSON Schema validation on transform output, and **primary** spawn with explicit argv and capture files. Complements **`session_actions`**; see [session-actions.md](../../../docs/ft/coder/session-actions.md) (**Session action pipeline** section).
- **Subprocess contract**: Mapper and transform children receive **`TDDY_SESSION_CHANNEL_MANIFEST_JSON`**. Mapper stdin receives caller JSON; stdout must be a single JSON object with **only** **`args`** and **`env`**. Primary and subprocess paths use **`env_clear`** then caller-supplied **`envs`** (plus the manifest variable where set).
- **Dependencies**: **`glob`**, **`jsonschema`**, **`serde_json`**, **`log`**.
- **Tests**: **`session_action_resolve_unit`** (this crate), **`session_action_pipeline_integration`** (tddy-tools).
