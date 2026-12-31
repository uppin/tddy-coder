# flat-t4 n54: the coder is handed its session engines (#flat-t4 54)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- First slice of n54. The engines behind a coder session are built by the binary and handed to the run in `RunEngines`:
  the action runtime, the tool host, the exec-tool engine, the PTY spawner, the session catalog and the build server.
- `tddy-coder` then names no implementation of `tddy-actions`, `tddy-bsp`, `tddy-pty`, `tddy-session-catalog` or
  `tddy-tool-engine`.
- `tddy-coder` and `tddy-demo` build the engines through one function in `tddy-coder-cli`. Today each has its own copy.
- No behaviour changes.

## Rows cut

| Row | From | To |
|---|---|---|
| P69 | `tddy-coder` | `tddy-bsp` |
| P81 | `tddy-coder` | `tddy-session-catalog` |
| P83 | `tddy-coder` | `tddy-tool-engine` |
| P441 | `tddy-coder` | `tddy-actions` |
| P443 | `tddy-coder` | `tddy-pty` |

The node's other rows stay, each with a node under `## Follow-up`: P68, P76, P77, P79, P80, P82, P84, P85, T37.

## Boundaries

- Classes touched: `tddy-coder`, `tddy-session-catalog`, `tddy-bsp` (deep modules); `tddy-session-catalog/api`
  (interface); `tddy-coder-cli`, `tddy-demo` (wiring); `tddy-livekit-compat-tests` (wiring, tests only). No class changes.
- New edges: `tddy-coder` -> `tddy-actions/api`, `tddy-pty/api`, `tddy-pty/terminal` (library), `tddy-session-catalog/api`,
  `tddy-tool-engine/api`, and in tests `tddy-actions/testing`; `tddy-coder-cli` -> `tddy-pty`,
  `tddy-session-catalog`, `tddy-tool-engine` (the last is a dev edge today); `tddy-livekit-compat-tests` -> `tddy-pty`.
- Edges gone besides the rows: `tddy-coder` -> `tddy-build/api`; `tddy-demo` -> `tddy-build`, `tddy-build/plugins`,
  `tddy-actions`, `tddy-task`.
- `tddy-coder/Cargo.toml` names `bytes = "1"`, which it reaches through `tddy-pty`'s re-export today. The crate is in the
  lock already and other packages name it. No crate is new to the repository.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`; `config.rs`, which T37's test reads; the CLI flags;
  the gRPC, web and TUI surfaces; the statics of `tddy-session-actions` and `tddy-toolcall` that `run_main` fills.
- Size (`lines.py`, production / tests):

| Package | Now | After, about |
|---|---|---|
| `tddy-coder` | 6,702 / 9,122 | 6,660 / 8,230 |
| `tddy-coder-cli` | 305 / 2,279 | 400 / 3,280 |
| `tddy-demo` | 89 / 3 | 75 / 3 |
| `tddy-session-catalog` | 583 / 109 | 620 / 109 |
| `tddy-session-catalog/api` | 66 / 0 | 71 / 0 |

  Treatment: none. `run.rs` is an open code issue (2,360 production lines); this slice takes about 50 lines out of it.

## Placement

**Streak:** `#flat-t4`, node 54, slice 1
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/coder-assembly`
**Why standalone:** every port it needs is on `master`.

## Dependencies

It needs no open PR. Overlaps; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1622 (n45, draft; planned edits) | `session_participant/terminal_manager.rs`, `terminal_session_adapter.rs` (import lines) and `two_server_parity_acceptance.rs`, which moves here: a rebase must carry its import edits to the new path |
| #1617 (n49, ready) | `Cargo.lock` |
| #1620 (n52, draft; planned edits) | `Cargo.lock` |
| #1624 (n66, draft; planned edits) | `Cargo.lock` |
| #1625 (n48, draft; planned edits) | `Cargo.lock`, `bazel/acceptance/flat-ports-discovery-ports.txt` |

None of the five cuts a row of `tddy-coder`.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P69.json`, `P81.json`, `P83.json`, `P441.json` and `P443.json`, so `guard_test`
fails on exactly those five edges until `/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1. Best after #1622 if that is close, because of the moved suite.
**Greenable independently:** yes.
**Blocks:** the follow-up nodes below, which extend `RunEngines` and `tddy-coder-cli/src/engines.rs`.

## Plan

### 1. `tddy-session-catalog`: one method on an existing port

`SessionCatalogs` in `api/mod.rs` gains:

```rust
    /// Fill the catalog of `session_dir` from `sources` for later reads, without registering it in this process. Returns
    /// when the scan has ended; the error is a catalog that could not be opened, as text.
    async fn populate(
        &self,
        session_dir: &Path,
        sources: SessionCatalogSources<'_>,
    ) -> Result<(), String>;
```

`SqliteSessionCatalogs` implements it with what `run.rs`'s `spawn_session_catalog_populate` does today: `catalog_db_path`,
`store::open_pool`, `PopulateCatalogTask` with the registered `build_catalog_provider()`, `spawn_with` under
`POPULATE_TASK_KIND` and the session's id, then the wait for a terminal status. It does not insert into `CATALOG`, as today.
A scan that fails stays unreported, as today.

The trait's one other implementor is `UnusedCatalogs` in the unit tests of `tddy-bsp/src/lib.rs`; it gets the method as
`unreachable!`, like its neighbour.

### 2. `tddy-coder`: the ports

New `src/session_build_server.rs`, beside the crate's other consumer-owned ports (`SessionParticipantHost`,
`SpecializedBackendFactory`):

```rust
/// The session a build server answers for.
pub struct BuildServerSession {
    pub session_dir: PathBuf,
    pub repo_root: PathBuf,
    pub tddy_data_dir: PathBuf,
}

/// Makes the build server a session's room participant serves.
pub trait SessionBuildServer: Send + Sync {
    fn service_entry(&self, session: BuildServerSession) -> tddy_rpc::ServiceEntry;
}
```

`RunEngines` in `run.rs`. Its fields `build_engine` and `plugins` go: the run used them only to build the catalog provider
and the BSP service.

```rust
#[derive(Clone)]
pub struct RunEngines {
    pub tasks_factory: Arc<dyn tddy_task_api::api::TasksFactory>,
    pub action_runtime: Arc<dyn tddy_actions_api::api::ActionRuntime>,
    pub tool_host: Arc<dyn tddy_actions_contract::ToolHost>,
    pub exec_tools: Arc<dyn tddy_tool_engine_api::api::exec_tools::ExecTools>,
    pub pty: Arc<dyn tddy_pty_api::api::PtySpawner>,
    pub catalogs: Arc<dyn tddy_session_catalog_api::api::SessionCatalogs>,
    pub build_server: Arc<dyn SessionBuildServer>,
}
```

### 3. `tddy-coder`: every use of the five crates

Listed with `grep -rnE "tddy_(actions|bsp|pty|session_catalog|tool_engine)\b" packages/tddy-coder/{src,tests}`, comments aside:

| Row | Place | Uses | Becomes |
|---|---|---|---|
| P441 | `run.rs` `run_main` | `ProcessRuntime` | `engines.action_runtime` |
| | `run.rs` `create_backend_for_args` | `tool::ProcessToolHost::new(fs.clone())` | a parameter `tool_host: &Arc<dyn ToolHost>` |
| | `run.rs` `run_full_workflow_tui`, the deferred start | the same | a clone of `engines.tool_host` |
| | `run.rs`, 4 unit tests | `ProcessToolHost` over `DiskFs` | `tddy_actions_testing::a_tool_host(..).build()`; none of them reaches the host |
| P69 | `run.rs` `run_daemon`, `run_full_workflow_tui` | `build_catalog_provider(engine, plugins)` | leaves for the wiring, step 4 |
| | `run.rs` `run_daemon` | `BspServiceImpl`, `BspServiceDeps` | `engines.build_server.service_entry(..)` |
| P81 | `run.rs` `run_daemon`, `run_full_workflow_tui` | `register_build_catalog_provider` | leaves for the wiring, step 4 |
| | `run.rs` `spawn_session_catalog_populate` | `read::catalog_db_path`, `store::open_pool`, `PopulateCatalogTask`, `build_catalog_provider`, `populate::POPULATE_TASK_KIND` | `catalogs.populate(..)` on the same thread and runtime; both log lines stay |
| | `run.rs` `run_daemon` | `SqliteSessionCatalogs` | leaves for the wiring, step 4 |
| P83 | `exec_tool_service.rs` | `EXEC_TOOL_SERVICE` | `api::exec_tool` |
| | `connection_service_participant.rs` (2) | `tool_catalog()` | `api::catalog` |
| | the same, `CoderSessionToolExecutor::execute` | `execute_tool(fs, root, name, args, tasks, id)` | a field `engine: Arc<dyn ExecTools>`, called with `extra_env: &[]`, which is what `execute_tool` passes |
| | `connection_service_participant/tests.rs` | `tool_catalog()` | `api::catalog` |
| | `tests/two_server_parity_acceptance.rs` | `EXEC_TOOL_SERVICE` | the suite moves, step 5 |
| P443 | `terminal_manager.rs` | `PtyRegistry` (3), `PtySpawnSpec`, `PtyEnvBase`, `PtyReady` | `tddy_pty_api::api` |
| | the same | `PtyRuntime::spawn(tasks, registry, spec, ready_tx)` | a field `pty: Arc<dyn PtySpawner>`, `spawn_with_exit_hook(.., None)`, which is what `spawn` calls |
| | the same | `strip_resize` | `tddy_pty_terminal::strip_resize` |
| | the same, and `terminal_session_adapter.rs` | `Bytes` | `bytes::Bytes` |
| | `tests/two_server_parity_acceptance.rs` | `Bytes` (2) | the suite moves, step 5 |

Signatures that change:

- `TerminalManager::new(tasks: Arc<dyn Tasks>, pty: Arc<dyn PtySpawner>) -> Self`. Callers: `run.rs` (2),
  `session_participant/mod.rs`, unit tests in `activity_service.rs` (2) and `connection_service_participant/tests.rs`, and
  the moved suite (3).
- `SessionParticipantOptions` gains `pub pty: Arc<dyn PtySpawner>`. Literals: `tests/participant_host_port.rs`;
  `tddy-livekit-compat-tests`: `coder_serves_connection_service_from_participant.rs` (2),
  `coder_publishes_session_metadata_to_participant.rs`.
- `CoderSessionToolExecutor` gains `pub engine: Arc<dyn ExecTools>`. Literals: `run.rs` (2), the unit test that moves,
  `coder_serves_connection_service_from_participant.rs`.
- `create_backend_for_args`, `run_acp_agent` and `run_full_workflow_plain` gain `tool_host`; each then has 6 parameters.
- `spawn_session_catalog_populate` takes `catalogs`; it then has 7 parameters.

`BUILD.bazel` names the api targets. `Cargo.toml` drops `tddy-bsp` and `tddy-build`, keeps the other four crates because an
api has no Cargo package, and gains `bytes`, `tddy-pty-terminal` and, for tests, `tddy-actions-testing`.

### 4. The wiring: `tddy-coder-cli`, `tddy-demo`

New `tddy-coder-cli/src/engines.rs`:

```rust
/// The engines a run of this binary works with, over `fs`. Registers the relayed build executor and the session catalogs'
/// build provider, both over the one build engine.
pub fn wire_engines(fs: Arc<dyn tddy_fs::Fs>) -> tddy_coder::RunEngines;

/// [`SessionBuildServer`] over `tddy-bsp`.
struct BspBuildServer { fs, engine, plugins, tasks, catalogs, actions }
```

- It holds what both `main.rs` files hold today (`TddyBuildEngine::plain(..)`, `build_executor::register`,
  `TaskRegistryFactory`, `plugin_registry()`) and what leaves `run.rs`: `ProcessRuntime`, `ProcessToolHost`,
  `register_build_catalog_provider`, `SqliteSessionCatalogs`, `BspServiceServer::new(BspServiceImpl::new(BspServiceDeps {
  .. }))` under `BspServiceServer::<BspServiceImpl>::NAME`. New are `NativePtySpawner` and `EngineExecTools`.
- `tddy-coder-cli/src/main.rs` and `tddy-demo/src/main.rs` call it where they build the build engine today, and pass the
  result to `run_main`.
- The files hold composition only.

**What installs or builds `tddy-coder` does not change.** The package, the target `//packages/tddy-coder-cli:bin-tddy-coder`
and the binary's name stay, so `bazel/binaries.tsv`, `./release`, `./install`, `scripts/bazel-e2e.sh` and the `test_bins` of
the other packages need no edit. `tddy-demo` keeps its target too.

### 5. Suites

Tests that start a real shell or run a real tool need an implementation, so they go to `tddy-coder-cli/tests`, the wiring
that builds it:

| Suite | From | Change |
|---|---|---|
| `two_server_parity_acceptance.rs` (whole, 1,073 lines) | `tddy-coder/tests` | `TerminalManager::new(.., Arc::new(NativePtySpawner))` (3), and its `Run:` line |
| `session_participant_engines_acceptance.rs`, new file with 5 moved tests | `connection_service_participant/tests.rs` | the engines, and copies of the helpers they use |

The five: `coder_session_tool_executor_runs_a_real_read_after_write_against_the_worktree_root`,
`start_terminal_session_returns_a_fresh_non_main_terminal_id`, `list_terminal_sessions_includes_a_started_bash_terminal`,
`send_terminal_input_is_accepted_for_a_started_terminal`, `stream_terminal_output_streams_a_started_shell_output`.

- Assertions stay as they are. `tddy-coder-cli` already has `tddy-terminal-rpc`, `tddy-service`, `tddy-rpc`,
  `tddy-task/contract`, `tddy-fs-testing`, `async-trait`, `prost` and `tempfile`; its `tokio` gains `sync`.
- The tests that stay start no terminal. They hand over a `PtySpawner` that is `unreachable!`, once in the crate's unit
  tests and once in `tests/participant_host_port.rs`.
- New, small, in `tddy-session-catalog/whole/wiring-tests/tests/session_catalog_acceptance.rs`: `populate` leaves a
  `catalog.db` that lists the session's action, and `session_catalog_on` finds nothing registered.

### 6. Lists, lock and docs

- `bazel/acceptance/`: the label of `two_server_parity_acceptance` moves to `//packages/tddy-coder-cli` in
  `agent-launch.txt`, `flat-deps-dead-edges.txt`, `flat-deps-fs-agent-launch.txt`, `flat-deps-stdio-contract.txt`,
  `flat-ports-build-engine-port.txt`, `flat-ports-discovery-ports.txt`, `flat-ports-task-terminals.txt`.
- `Cargo.lock` through `//:crates_repin`, never by hand.
- The suite's path in `docs/ft/coder/session-participant-rpc.md`, `docs/ft/daemon/terminal-sessions.md`, and three
  `docs/dev/todo/` entries (`2026-09-11-the-coder-terminal-coordinate-serves-seven-of-nine.md`,
  `2026-09-12-tddy-session-activity-has-no-tests-of-its-own.md`, `2026-09-12-the-acp-replay-framing-is-written-twice.md`).
- At wrap: `packages/tddy-terminal-rpc/docs/terminal-session-service.md` (the same path),
  `packages/tddy-session-catalog/docs/architecture.md` (ports, consumers), `packages/tddy-coder/docs/participant-host.md`
  (`run_main`), and the measurement in `packages/tddy-coder/docs/code-issues/oversized-file-run.md`.

## Decisions

- **D1, on the evidence: the assembly moves, `run.rs` does not.** The assembly is the lines that build another module's
  implementation, and those go to `tddy-coder-cli`. The rest of `run.rs` is behaviour: which goal runs, how a session is
  resumed, which agent is refused, the plain-mode loops, and 12 modules of unit tests over them. Rejected:
  - *moving `run.rs` whole*: about 5,100 lines of decisions would sit in a wiring crate, which planning rule 5 forbids;
  - *calling `tddy-coder` wiring*: it also holds `activity_service.rs` (1,430 lines) and the session participant; a class
    changed to make rows disappear is itself a violation. It would also turn T37 into an edge no row may hold.
- **Five rows, not fourteen.** These five fall to one change: a wider `RunEngines`. Four of the five crates have their
  port already. The others need different designs (a surface port, a renderer port, a recipe resolver) and touch other
  files, so one PR would not be reviewable.
- **T37 does not go first.** The node map wanted that because of the class change. `config.rs` stays where the test reads
  it. The test is in `tddy-spawn`, which the user is changing, so this node leaves it alone.
- **The build server is a port of `tddy-coder`, not an api of `tddy-bsp`.** The coder needs one thing, an entry to mount,
  and is its only user. An api would hold a trait of the coder's own shape. The crate already has two ports of this kind.
- **`populate` is a method of `SessionCatalogs`, not a second trait.** The same type answers, from the same sources.
- **The build provider is registered at startup**, not when the TUI or the LiveKit session begins. Its only readers in
  this process are the two catalog calls of those modes, both later, and the first registration wins as before.
- **One `ProcessToolHost` serves the run.** It holds only the filesystem and reads the environment on every call, so one
  instance answers as several did.
- **The moved suites go to `tddy-coder-cli/tests`, not to a new `tddy-coder/whole/wiring-tests`.** That package is the
  coder's wiring, and already has most of what they name. A new part would add a package for two files.
- **Existing degradations stay as they are**, such as the engine catalog shown when `tddy-tools list-tools` fails. This
  adds no fallback.
- **Contract self-review:** every use in `tddy-coder` of the five crates, tests included, has a line in step 3 and is in
  an api or a library, goes to the wiring, or moves with a suite. No row cascades. Nothing was built.

## Follow-up

The rest of n54. Each is one PR; those that edit `run.rs` land one at a time.

- **n54b coder-rpc-surface** (P79, P80): the gRPC, web and LiveKit entries that `run_daemon` and `run_full_workflow_tui`
  build from `tddy-service`, and the OAuth provider of `web_serving.rs`, behind a surface port that the wiring implements.
  The largest; split off P79 if it grows. The proto uses only need `tddy-service-interface`.
- **n54c coder-tui** (P84): a `VirtualTuis` factory (the trait is in `tddy-tui/api`), and ports for the event loop and
  `disable_raw_mode`. After n54b, which moves two of its three users.
- **n54d coder-terminal-rpc** (P82), needs #1622: the session and store traits are in the api after it; what is left is
  `build_terminal_session_entry`, injected.
- **n54e coder-agent-specs** (P76): the values are in the api since #1618; the registry load and the renderers need a port.
  Suites move.
- **n54f coder-recipes** (P85): a recipe resolver port. Best together with n37b, which needs the same one.
- **n54g coder-acp-mapping** (P68, and P4 `tddy-acp` -> `tddy-core`), needs #1625: `mapping.rs` moves into `tddy-coder`,
  and `tddy-acp` is deleted.
- **n54h coder-off-core** (P77), last: every `tddy_core::` path names its owner. n87 and n88 wait for it.
- **T37** (`tddy-spawn` -> `tddy-coder`): waits for the user's spawning change. It is one test that parses the spawned
  child's configuration as `tddy_coder::config::Config`.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P69.json`, `P81.json`, `P83.json`, `P441.json` and `P443.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
