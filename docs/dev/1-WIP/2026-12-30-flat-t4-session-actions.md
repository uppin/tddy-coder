# flat-t4 SA: the session-action engine in its own crate, behind a port for the relay (#flat-t4 57)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- The session-action engine (parsing, discovery, validation, invocation, the runtime slots) moves from `tddy-session-store` to `tddy-session-actions`, which today re-exports it. `tddy-session-store` keeps session files and its `api`.
- `tddy-session-store/api` gains one port, `SessionActionEngine`, beside the action values and `ActionSummaryLister` it already holds. `tddy-toolcall` answers `list-actions` and `invoke-action` through it.

## Rows cut

P371 `tddy-toolcall` -> `tddy-session-actions`, P514 `tddy-session-actions` -> `tddy-session-store`.

## Boundaries

- Classes: `tddy-session-actions`, `tddy-session-store` and `tddy-toolcall` are deep modules. No new package. The `tddy-session-store` note in `crates.json` stops saying that it runs session actions.
- New edges, none to an implementation from a deep module:
  - `tddy-session-actions` -> `tddy-session-store/api`, `tddy-actions/api`
  - `tddy-toolcall` -> `tddy-session-store/api`
  - tests only: `tddy-session-actions/whole/wiring-tests` -> `tddy-toolcall`, `tddy-stdio-testing`; `tddy-bsp/whole` and `tddy-session-catalog/whole/wiring-tests` -> `tddy-session-actions`
- `tddy-session-store` loses its edges to `tddy-actions/api` and `tddy-task/api`.
- Unchanged: manifest format, lookup order, JSON and exit codes on the wire, error texts, log targets, the `runtime` slots and who fills them. Every `tddy_core::session_actions::…` path resolves as before through the facade's existing glob.
- One new state: a relay whose program registered no engine refuses both verbs and says so. Both programs that host a relay register one.

## Placement

**Streak:** `#flat-t4` — node 57
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/session-actions`
**Why standalone:** the one node it needs, n27, has landed (#1592).

## Dependencies

No behaviour need on an open node. Shared files:

| Node | Overlap | Order |
|---|---|---|
| #1603 (n50, ready) | `tddy-coder/src/run.rs`; `tddy-toolcall` `api/mod.rs`, `src/toolcall/mod.rs`, `tests/github_source_from_environment.rs` | other lines; whoever lands second merges |
| #1593 (n28, draft) | `crates.json` | the same |

The other open nodes (#1598, #1600, #1602, #1604, #1605) are plans only today; none of the files below is in their diffs.

Needed by: n69.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the two row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 2
**Greenable independently:** yes
**Blocks:** n69

## Plan

### 1. `tddy-session-store/api`: the port

In `api/session_actions.rs`, after `ActionSummaryLister`:

```rust
/// Lists and runs the actions of a repository and a session.
pub trait SessionActionEngine: ActionSummaryLister {
    /// Resolve `action_id` in the per-repo store under `tddy_data_dir` (keyed by `repo_root`), then in
    /// the session overlay under `session_dir`; validate `data_json`; run it; return its record.
    fn invoke_action(
        &self,
        session_dir: Option<&Path>,
        repo_root: Option<&Path>,
        tddy_data_dir: &Path,
        action_id: &str,
        data_json: &str,
    ) -> Result<Value, SessionActionsError>;
}
```

### 2. The engine moves (P514)

`git mv packages/tddy-session-store/src/session_actions/{arch,authoring,invoke,list,manifest,paths,runtime,summary,tool_gate,validate}.rs` to `packages/tddy-session-actions/src/session_actions/`, with their in-crate tests. The store's `error.rs` and `mod.rs` go; `tddy_session_store::session_actions` ceases. Bodies stay as they are, imports aside: `crate::api::session_actions` and `super::error` become `tddy_session_store_api::api::session_actions`.

`session_actions/mod.rs` declares the modules, keeps `#[doc(hidden)] pub mod runtime`, and exports what the store's `mod.rs` exports today, so every name keeps its path in this crate. Signatures, unchanged:

| Module | Items |
|---|---|
| `arch` | `ensure_action_architecture(manifest_triple_or_label: &str) -> Result<(), SessionActionsError>` |
| `authoring` | `author_prompt(description: &str, suggested_id: Option<&str>) -> String`, `extract_manifest_yaml(answer: &str) -> String`, `prevalidate_manifest_yaml(yaml: &str) -> Result<ActionManifest, String>`, `MAX_AUTHOR_ATTEMPTS`, `MAX_MANIFEST_BYTES` |
| `invoke` | `invoke_action_core(fs: &dyn Fs, session_dir: Option<&Path>, store_root: Option<&Path>, repo_root: Option<&Path>, action_id: &str, data_json: &str) -> Result<Value, SessionActionsError>`, `run_manifest_command(session_dir: &Path, repo_root: Option<&Path>, manifest: &ActionManifest, _validated_args: &Value) -> Result<Value, SessionActionsError>`, `finalize_invocation_record(manifest: &ActionManifest, record: &mut Value) -> Result<(), SessionActionsError>` |
| `list` | `list_action_summaries_on(fs: &dyn Fs, session_dir: Option<&Path>, repo_root: Option<&Path>, tddy_data_dir: &Path, query: &DiscoveryQuery) -> Result<ActionListResult, SessionActionsError>`, `FsActionSummaryLister::new(fs: Arc<dyn Fs>) -> Self` |
| `manifest` | `parse_action_manifest_file_on(fs: &dyn Fs, path: &Path) -> Result<ActionManifest, SessionActionsError>`, `parse_action_manifest_yaml(text: &str) -> Result<ActionManifest, SessionActionsError>` |
| `paths` | `derive_repo_key(canonical_repo_root: &Path) -> String`, `repo_actions_root(tddy_data_dir: &Path, repo_key: &str) -> PathBuf`, `resolve_action_manifest_path(session_dir: Option<&Path>, store_root: Option<&Path>, action_id: &str) -> Result<PathBuf, SessionActionsError>`, `resolve_allowlisted_path_on(fs: &dyn Fs, session_dir: &Path, repo_root: Option<&Path>, raw: &str, purpose: &'static str) -> Result<PathBuf, SessionActionsError>` |
| `runtime` | the whole module: `set_tasks_factory(factory: Arc<dyn TasksFactory>)`, `set_action_runtime(runtime: Arc<dyn ActionRuntime>)`, `action_manifest_to_spec`, `run_manifest_blocking`, and the job helpers `runner.rs` calls (`block_on`, `session_tasks`, `start_manifest_async`, `schedule_async_log_mirror`, `task_status_for_job`, `cancel_task_on`, `write_channel_logs`) |
| `summary` | `parse_test_summary_from_process_output(stdout_stderr: &str) -> Result<TestSummary, SessionActionsError>`, `invocation_record_summary_value(summary: &TestSummary) -> Value` |
| `tool_gate` | `session_action_tools_enabled() -> bool`, `SESSION_ACTION_TOOLS_ENV` |
| `validate` | `validate_authored_manifest(manifest: &ActionManifest) -> Result<(), SessionActionsError>`, `validate_action_arguments_json`, both unchanged |

The api's values (`ActionManifest`, `ActionSummary`, `ActionListResult`, `DiscoveryQuery`, `TestSummary`, `SessionActionsError`, `classify_session_actions_exit_code`) stay where they are; `session_actions/mod.rs` names them at the paths it exports today.

The other two uses of the store in `tddy-session-actions` are in the api already: `WorkflowError` (`runner.rs`, `session_dir.rs`) and `default_tddy_data_dir` (`session_dir.rs`). The `use tddy_session_store::…` lines in `lib.rs` go; the files name the api.

New `session_actions/engine.rs`: `FsSessionActionEngine { fs: Arc<dyn Fs> }`, `new(fs: Arc<dyn Fs>) -> Self`. It implements `ActionSummaryLister` with `list_action_summaries_on`, and `SessionActionEngine` with the store root the relay computes today (`canonicalize`, else the path as given; `derive_repo_key`; `repo_actions_root`), then `invoke_action_core`. `invoke_action_in_session_dir_on` has the same three lines and shares them through one private function.

### 3. `tddy-toolcall` (P371)

Every use of the crate is in `src/toolcall/listener.rs`, through a private `use` in `lib.rs`:

| Use | After |
|---|---|
| `DiscoveryQuery`, `classify_session_actions_exit_code` | `tddy-session-store/api` |
| `list_action_summaries_on` | `ActionSummaryLister::list_action_summaries` on the registered engine |
| `invoke_action_core`, `derive_repo_key`, `repo_actions_root` | `SessionActionEngine::invoke_action`. The store root `handle_list_actions` also computes is thrown away today; it goes |

- New `src/toolcall/session_actions.rs`, in the shape of `restructure.rs`: `register_session_action_engine(engine: Arc<dyn SessionActionEngine>)`, first registration wins, and `session_action_engine() -> Option<Arc<dyn SessionActionEngine>>`. Exported from `toolcall/mod.rs`.
- With none registered, `list-actions` answers `ToolCallResponse::Error` and `invoke-action` answers `ActionInvokeError` with exit code 1. Both messages name `register_session_action_engine`. The request is parsed first, so a malformed request fails as it does today.
- Both calls stay inside `spawn_blocking`, with the same log lines and panic answers.
- `ToolcallRpcService` loses its `fs` field, which only these two handlers read. `new` and `with_transition_handler` lose the parameter. The `start_toolcall_listener*` functions keep theirs: they remove the socket file.

Construction sites of `ToolcallRpcService`, one argument less each:

| File | Sites |
|---|---|
| `tddy-toolcall/src/toolcall/listener.rs` | 3 (one production, two in tests) |
| `tddy-toolcall/tests/github_source_from_environment.rs`, `tests/github_token_request_acceptance.rs` | 1 each |
| `tddy-cli-sessions/src/session_toolcall.rs` | 1; `accept_fs` goes with it |
| `tddy-tools/src/github_credential.rs`, `src/server.rs` (tests) | 1 each |
| `tddy-github/whole/wiring-tests/tests/github_rest_call_carries_the_session_hosts_token.rs` | 1 |

### 4. Programs that register the engine

| Program | Where |
|---|---|
| `tddy-coder` (and `tddy-demo`) | `run.rs` `run_main`, beside `set_action_runtime`, over the `fs` its listeners get |
| `tddy-daemon` (and the desktop app) | `runtime/integrations.rs` `Registries::open`, beside `set_action_runtime`, over the `DiskFs` its session manager gets |

Both name `tddy_core::session_actions::FsSessionActionEngine` and `tddy_core::toolcall::register_session_action_engine`, through the facade edge they have. `tddy-tools-cli` and `tddy-sandbox-app` host no relay listener: they call the engine directly, and do not change.

### 5. Other callers of the moved engine

| Caller | Change |
|---|---|
| `tddy-bsp/whole` `bsp_service_acceptance`, `daemon_bsp_service_acceptance`, `session_catalog_populate` | `FsActionSummaryLister` from `tddy_session_actions::session_actions`; `DiscoveryQuery` from the store's api |
| `tddy-session-catalog/whole/wiring-tests` `session_catalog_acceptance`, `session_catalog_red` | the same |
| `tddy-coder`, `tddy-daemon`, `tddy-tools`, `tddy-tools-cli`, `tddy-sandbox-app` | none: they use `tddy_core::session_actions` |

### 6. Suites

| Suite | To |
|---|---|
| in-crate tests of `authoring.rs` and `tool_gate.rs` | move with their files |
| `tddy-session-store/tests/fs_port.rs` `an_action_manifest_is_parsed_from_the_port` | `tddy-session-actions/tests/fs_port.rs`; the file's other tests stay |
| `tddy-toolcall/tests/toolcall_stdio_relay_list_invoke_action_acceptance.rs` | `tddy-session-actions/whole/wiring-tests/tests/`, over `FsSessionActionEngine`, every assertion kept |
| `listener.rs` `toolcall_rpc_service_dispatches_list_actions_directly_without_a_presenter` | stays, over a fake engine that answers no actions |

New: `tddy-toolcall/tests/session_actions_without_an_engine_are_refused.rs` pins both refusals. It is a file of its own because the slot is one per process.

`tddy-core/tests/session_store_shape.rs`: `STORAGE_CRATE_WORKSPACE_DEPENDENCIES` drops `tddy-actions` and `tddy-task`, and its comments and those of `jsonschema_stays_with_the_session_action_pipeline` say where the engine is.

### 7. Manifests

- `tddy-session-store/BUILD.bazel` drops `tddy-actions/api` and `tddy-task/api`. `Cargo.toml` drops `tddy-actions`, `tddy-task`, `dashmap`, `jsonschema`, `log`, `regex`, `tokio` and `serial_test`. It keeps `chrono`, `serde`, `serde_json`, `serde_yaml` and `thiserror`, which its `api` target reads from there.
- `tddy-session-actions/BUILD.bazel` swaps `tddy-session-store` for its api and gains `tddy-actions/api`. `Cargo.toml` gains `tddy-actions`, `dashmap`, `regex`, `serde_yaml`, `tokio` and, for tests, `serial_test`, at the versions the store names. No crate is new to the workspace.
- `tddy-toolcall`: `tddy-session-actions` becomes the store's api, with `tddy-session-store` standing in for it in `Cargo.toml`.
- The two other `whole` packages of § 5 and the wiring tests of § 6 follow Boundaries.
- `//:crates_repin` for `Cargo.lock`. The label of the moved relay suite changes in `bazel/acceptance/{flat-deps-stdio-contract,rpc-transports,flat-deps-fs-changeset-crates}.txt`.

### 8. Gates

Guard; `-Dwarnings` builds and test-target builds of `tddy-session-store` with its api, `tddy-session-actions` with its wiring tests, and `tddy-toolcall`; test-target builds of `tddy-core`, `tddy-tools`, `tddy-bsp/whole`, `tddy-session-catalog/whole/wiring-tests` and `tddy-github/whole/wiring-tests`; builds of `tddy-cli-sessions`, `tddy-coder` and `tddy-daemon`, about 10 targets a batch.

## Decisions

- **The engine goes up to `tddy-session-actions`, not the jobs and the pipeline down to the store.** Only tests-only wiring parts use `tddy_session_store::session_actions`, so no deep module needs a new edge. Moving down also cuts P514, but it leaves an empty crate that P95 still names, and gives the storage crate a changeset reader and a process pipeline.
- **The action values stay in `tddy-session-store/api`.** `tddy-bsp` and `tddy-session-catalog` with its `api` name them there. A `tddy-session-actions/api` would repoint them and cut no row.
- **The port is in that api too, as a subtrait of `ActionSummaryLister`.** It speaks only its values, and one registration covers both verbs. `tddy-toolcall/api` was rejected: `tddy-session-actions` would then have to know the relay in order to implement it.
- **`FsActionSummaryLister` stays.** The catalog needs listing only, and has it injected as such.
- **A process-wide slot in `tddy-toolcall`, not a per-listener handler.** Build, LSP and restructure executors reach the relay the same way, and the same two programs fill the engine's own slots. A handler per listener would go through `set_up_managed_workflow` and `resume_managed_workflow`, which take 10 and 11 parameters, and their callers in `tddy-agent-launch`. The slot is in the implementation: an api holds no statics.
- **The port hides the filesystem.** `ActionSummaryLister` does. Passing `fs` per call would keep the constructors, but would put the filesystem contract in the api for two methods. In both programs the engine gets the filesystem the listener had.
- **`tddy-coder` names the engine through `tddy-core`.** A direct edge to `tddy-session-actions` would be a new row. It goes with P77.
- **Code issues.** `oversized-file-listener` (859 production lines) shrinks a little; its split is not part of this node. `complexity-runner-stop-session-action-job` is not touched. Neither is claimed.
- **Contract self-review:** the two deleted files are the two rows of `Rows cut`. Every `tddy_session_store::` use in `tddy-session-actions` and every `tddy_session_actions::` use in `tddy-toolcall`, tests included, was listed: each moves in § 2, is in the api today, or goes through the port in § 3. `guard_test` fails on these two edges and no other. No row is left out.

## Risks

- `tddy-session-store/api` is low in the graph: the new trait rebuilds much of the workspace once.
- A program that hosts a relay and registers no engine now refuses `list-actions`, which needed no injection before. The two programs above are all of them in `src` today; a new one gets the refusal text.
- `runtime.rs` holds the process-wide slots. The move must leave one copy: a second one would read as "not injected".

## Follow-up

None: both rows fall.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
