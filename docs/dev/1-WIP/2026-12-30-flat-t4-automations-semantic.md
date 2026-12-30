# flat-t4 n52: automations and the semantic index behind apis (#flat-t4 52)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-automations/api` gains the refusals, the engine's ports, and two ports of its own: the kept automations and the
  running engine. `tddy-daemon-rpc` and `tddy-session-lifecycle` name only that api.
- `tddy-semantic-index` gets an `api/` with one port, `SemanticIndexer`. `tddy-agent-launch` and `tddy-session-split`
  name only that api.
- `tddy-daemon` opens the automations store and installs it and the indexer on the session host.
- No behaviour changes in the daemon.

## Rows cut

| Row | From | To |
|---|---|---|
| P24 | `tddy-agent-launch` | `tddy-semantic-index` |
| P124 | `tddy-daemon-rpc` | `tddy-automations` |
| P281 | `tddy-session-lifecycle` | `tddy-automations` |
| P329 | `tddy-session-split` | `tddy-semantic-index` |

No row of the node is left out. After it, no allowlist row points to either target.

## Boundaries

- New edges: `tddy-daemon-rpc`, `tddy-session-lifecycle` -> `tddy-automations/api`; `tddy-agent-launch`,
  `tddy-session-split`, `tddy-session-lifecycle` -> `tddy-semantic-index/api`; `tddy-daemon` (wiring) -> both
  implementations; `tddy-daemon-rpc/whole/wiring-tests` -> `tddy-automations`.
- `tddy-semantic-index/api` depends on `tddy-fs/contract` and `tddy-task/api`. No external crate is new to the workspace;
  `tddy-semantic-index` starts to use `thiserror`.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`; the format of `automations.json`; the schedule and
  engine logic; chunking, embedding, the vector store; and the `SemanticSearch` tool of `tddy-tool-engine`, which spells
  the environment variable itself.
- Size (`lines.py`, production / tests): `tddy-agent-launch` 36,040 / 20,992, `tddy-daemon-rpc` 25,654 / 46,770,
  `tddy-session-lifecycle` 19,875 / 48,704 and `tddy-daemon` 6,868 / 17,947 are over a limit. They get path, type and
  field changes, one small wiring module and two small tests; `tddy-daemon-rpc` loses three suites.
  `tddy-session-split` 4,233 / 2,254, `tddy-automations` 792 / 1,409 (api 201), `tddy-semantic-index` 496 / 488.
  Treatment: none.

## Prerequisites

Open code issues in files this node edits, all unclaimed. None is absorbed; re-measure at wrap:

- [cli_session_worktree.rs](../../../packages/tddy-agent-launch/docs/code-issues/oversized-file-cli-session-worktree.md),
  [opencode_cli_spawn.rs](../../../packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn.md) and its
  [start function](../../../packages/tddy-agent-launch/docs/code-issues/complexity-opencode-cli-spawn-start-cli-harness-session.md),
  [start_sandboxed_cli_harness_session](../../../packages/tddy-agent-launch/docs/code-issues/complexity-svc-start-sandboxed-cli-harness-session-start-sandboxed-cli-harness-session.md):
  one or two lines each.
- [service_util.rs](../../../packages/tddy-session-split/docs/code-issues/oversized-file-service-util.md): one function
  changes and does not grow.

## Placement

**Streak:** `#flat-t4`, node 52
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/automations-semantic`
**Why standalone:** the node map gives it no needs.

## Dependencies

It needs no open PR. Overlaps; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1612 (n63, ready) | `BUILD.bazel` and `Cargo.toml` of `tddy-agent-launch` and `tddy-session-lifecycle` |
| #1616 (n38, ready) | `tddy-daemon-rpc`: `BUILD.bazel`, `Cargo.toml`, `tests/support/mod.rs`, and `BUILD.bazel`, `Cargo.toml`, `README.md` of `whole/wiring-tests`; manifests of `tddy-session-lifecycle`; root `BUILD.bazel`, `Cargo.lock`; seven `bazel/acceptance/` lists |
| #1615 (n40, draft; planned edits) | `launch_ports.rs`, `handler_state.rs`, `svc_host_groups.rs`, `exec_tool.rs`, `daemon_home.rs`, `runtime/mount.rs` (the same builder chain), `tests/support/mod.rs`, the same manifests and lists |
| #1617 (n49, draft; planned edits) | `launch_ports.rs`, `handler_state.rs`, `svc_host_groups.rs`, manifests of `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon` and `tddy-daemon-rpc/whole/wiring-tests`; the lists |
| #1618 (n55, draft; planned edits) | root `BUILD.bazel`, `Cargo.lock`, `flat-api-actions-api.txt`, `flat-api-fs-entry-points.txt` |

**Land after #1616.** It gives the wiring part what the three moved suites need: `tddy-automations`, the other crates of
`tests/support/mod.rs`, and `test_compile_data` for sharing that module. Without it this node adds them itself.

The operator's own change to the daemon, the supervisor and the per-user service may meet this node in
`tddy-daemon/src/runtime/mount.rs`: about four lines here.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P24.json`, `P124.json`, `P281.json` and `P329.json`, so `guard_test` fails on
exactly those four edges until `/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1, best after #1616. Not beside #1615 or #1617: they edit the same host fields.
**Greenable independently:** yes. Steps 1 to 3 (automations) and steps 4 to 6 (semantic index) are independent.
**Blocks:** no node.

## Plan

### 1. `tddy-automations/api`

Moved as they are, with derives, messages and doc comments:

| Api module | From | Items |
|---|---|---|
| `error` | `src/error.rs` (removed) | `AutomationError { InvalidName(String), InvalidTrigger(String), InvalidAction(String), TooMany { limit: usize }, NotFound(String), Store(String) }` |
| `ports` | `src/engine.rs` | `TargetState { Idle, Busy, Stopped }`; `SessionEvent { scope: ProjectScope, session_id: String, kind: String }`; the trait `AutomationPorts` |

`AutomationPorts` keeps its five methods and signatures. `stop_session` and `resume_session` lose their default bodies,
and `NO_LIFECYCLE_ACTIONS` goes with them (see Decisions).

New ports, `api/host_automations.rs`:

```rust
/// The automations kept on this host, as the tools, the operator's listing and the runner reach them.
pub trait HostAutomations: Send + Sync {
    /// The automations clock: what a new or changed trigger is anchored to.
    fn now_unix_ms(&self) -> u64;
    fn create(&self, scope: &ProjectScope, new: NewAutomation, now_unix_ms: u64) -> Result<Automation, AutomationError>;
    /// `scope`'s automations, oldest first.
    fn list(&self, scope: &ProjectScope) -> Vec<Automation>;
    fn update(
        &self,
        scope: &ProjectScope,
        automation_id: &str,
        patch: AutomationPatch,
        now_unix_ms: u64,
    ) -> Result<Automation, AutomationError>;
    fn delete(&self, scope: &ProjectScope, automation_id: &str) -> Result<(), AutomationError>;
    /// The engine that runs these automations, delivering through `ports`.
    fn engine(self: Arc<Self>, ports: Arc<dyn AutomationPorts>) -> Arc<dyn AutomationRuns>;
}

/// The engine over one host's automations.
#[async_trait]
pub trait AutomationRuns: Send + Sync {
    async fn tick(&self, now_unix_ms: u64);
    async fn on_session_event(&self, event: &SessionEvent, now_unix_ms: u64);
}
```

- `api/BUILD.bazel` gains `thiserror-2.0.18` and the proc-macro crate `async-trait`.
- `AutomationStore` implements `HostAutomations` by delegating to its inherent methods; `engine` is
  `Arc::new(AutomationEngine::new(self, ports))`. `AutomationEngine` implements `AutomationRuns` the same way.
- `open`, `get`, `all`, `put_progress` and `advance_clock` stay inherent: only wiring, the engine and own tests use them.
- `src/lib.rs` drops the moved names from its `pub use` lists. Own suites (`tests/`, both support modules) name them
  through `tddy_automations::api`. `RecordingPorts` gets the two methods, which panic: no test over it stops or resumes.

### 2. `tddy-session-lifecycle` (P281)

```rust
impl DaemonSessionHost {
    pub fn with_automations(self, automations: Arc<dyn HostAutomations>) -> Self     // was Arc<AutomationStore>
    pub fn automations(&self) -> Option<Arc<dyn HostAutomations>>
}
```

- `svc_automations_wiring.rs`: the two signatures. `with_automations_opened` goes; its one caller is `tddy-daemon`.
- `svc_host_groups.rs`: the type of the `automations` install. `None` still means a host that keeps none.

### 3. `tddy-daemon-rpc` (P124)

| File | Change |
|---|---|
| `src/exec_tool.rs` | `automation_engine: Option<Arc<dyn AutomationRuns>>`, `automations: Option<Arc<dyn HostAutomations>>`; `from_host` calls `automations.engine(Arc::new(AutomationDelivery::from_host(..)))` |
| `src/exec_tool/automation_runner.rs` | import paths; `automation_engine()` and `run` take the port |
| `src/exec_tool/project_home/daemon_home.rs`, `src/project.rs` | the field's type |
| `src/exec_tool/project_home/automations.rs` | import paths; the four calls are the port's methods |
| `src/project/automations.rs` | import paths; `automations()` answers the port |
| `src/families.rs` | `automation_engine(&self) -> Option<Arc<dyn AutomationRuns>>` |
| `tests/support/mod.rs` | `a_host_running_automations(instance_id, peers, automations: impl FnOnce(&Path) -> Arc<dyn HostAutomations>)`; the caller opens the store in the directory it is given |

### 4. `tddy-semantic-index/api` (new)

```rust
/// The variable the jailed `SemanticSearch` tool finds the session's index by.
pub const SEMANTIC_INDEX_DB_ENV: &str = "TDDY_SEMANTIC_INDEX_DB";

/// One session's worktree to index.
pub struct SessionIndexRequest<'a> {
    pub data_dir: &'a Path,
    pub session_id: &'a str,
    pub worktree_root: &'a Path,
    pub session_dir: &'a Path,
}

/// Why a session has no index. Each holds the cause, as today's messages carry it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SemanticIndexError {
    #[error("{0}")]
    NoEmbedder(String),
    #[error("{0}")]
    Failed(String),
}

/// Indexes a session's worktree into its session directory.
#[async_trait]
pub trait SemanticIndexer: Send + Sync {
    /// Waits until the index is complete, and answers the path of its database.
    async fn index_session(
        &self,
        fs: Arc<dyn Fs>,
        tasks: &dyn Tasks,
        request: SessionIndexRequest<'_>,
    ) -> Result<PathBuf, SemanticIndexError>;
}
```

- `BUILD.bazel`, `lib.rs`, `mod.rs` as the guide has them; `has_api = True` on the parent; a line in the root `BUILD.bazel`.
- `src/session_indexer.rs`: `pub struct LocalSemanticIndexer;` runs `production_embedder` (its error is `NoEmbedder`)
  and then the unchanged `run_semantic_index_blocking` (its error is `Failed`).
- `semantic_index_env` is removed: its one caller builds the pair from the constant and the answered path.
  `semantic_index_db_path` stays. In `tests/semantic_index_wiring.rs` the test of the pair goes; the next test already
  checks the path, and step 5 tests the pair.
- One new test: `LocalSemanticIndexer` without the `local-model` feature answers `NoEmbedder` naming that feature.

### 5. `tddy-session-split` (P329) and `tddy-agent-launch` (P24)

```rust
// tddy-session-split/src/service_util.rs
pub async fn index_session_worktree(
    indexer: &dyn SemanticIndexer,
    fs: &Arc<dyn Fs>,
    tasks: &dyn Tasks,
    request: SessionIndexRequest<'_>,
) -> Result<PathBuf, Status>
```

`NoEmbedder` becomes today's `failed_precondition("semantic index requested but no embedder is available: ..")`, `Failed`
today's `internal("semantic index failed: ..")`. Only `tddy-agent-launch` calls it:

| File | Change |
|---|---|
| `src/launch_ports.rs` | `LaunchSessions` gains `semantic_indexer: Arc<dyn SemanticIndexer>` |
| `src/cli_session_worktree.rs` | `SemanticIndexStart` gains `indexer: &'a dyn SemanticIndexer`; `semantic_index_env` pushes `(SEMANTIC_INDEX_DB_ENV, path)` with the answered path |
| `src/opencode_cli_spawn/session_start.rs`, `src/opencode_cli_spawn.rs` | `CliSessionStart` carries the indexer to `SemanticIndexStart` |
| `src/cli_branch_starts.rs` (two), `src/svc_start_sandboxed_cli_harness_session.rs`, `src/svc_index_workspace_worktree.rs` | pass `&*self.semantic_indexer` |

New tests, each over a fake indexer:

- `src/cli_session_worktree/semantic_index_env_tests.rs`: an index that was asked for puts the variable and the answered path in the
  environment; a start that asked for none never calls the indexer.
- `tddy-session-split/tests/index_session_worktree.rs`: the status code and text of each error.

### 6. Injection

- `tddy-session-lifecycle`: `HostPorts` gains `semantic_indexer: Arc<dyn SemanticIndexer>`; `handler_state.rs` passes it to
  `LaunchSessions`. New `svc_semantic_index_wiring.rs`:
  `with_semantic_indexer(self, indexer: Arc<dyn SemanticIndexer>) -> Self`, and `NoSemanticIndexer`, the unwired value. It
  answers `NoEmbedder`, naming that builder, in the shape of `NoWorkspaceSandboxProvisioner`.
- `tddy-daemon/src/runtime/mount.rs`, in the existing chain: `.with_automations(Arc::new(AutomationStore::open(&data_dir, now)?))`
  where `with_automations_opened` stood, so the store opens at the same point and its failure still stops the daemon; and
  `.with_semantic_indexer(Arc::new(LocalSemanticIndexer))`.
- The cargo feature `local-model` of `tddy-daemon` forwards to `tddy-semantic-index/local-model` directly. The forwarding
  features of `tddy-session-lifecycle` and `tddy-agent-launch` go. Bazel turns the feature on nowhere, before or after.
- **New test**, `tddy-daemon/tests/runtime_installs_the_semantic_indexer.rs`: a start on a `runtime::build` daemon that asks for
  an index is refused with the text of `production_embedder` (`requires the 'local-model' build feature`), not with the
  one of `NoSemanticIndexer`. Nothing else would notice a missing builder call.

### 7. Suites

To `tddy-daemon-rpc/whole/wiring-tests`, because they run over the real store and engine. They keep every assertion and share
`tests/support/mod.rs` with `#[path]`. None has a capability tag:

| Suite | Tests |
|---|---|
| `project_automations_rpc_acceptance` | 3 |
| `project_home_automation_events_acceptance` | 3 |
| `project_home_automation_tools_acceptance` | 5 |

Suites that stay and pass unchanged, since the unwired host refuses with the same code and the same leading text:
`start_phase_acceptance::semantic_index_phase_is_streamed_when_enabled` (its module comment gives the new reason),
`workspace_session_start_acceptance::a_workspace_start_that_fails_after_seeding_leaves_no_agent_on_the_roster` and
`workspace_tool_sandbox_acceptance::a_semantic_index_that_cannot_be_built_stops_the_start_before_any_jail_is_provisioned`.

### 8. Manifests, lists and docs

- `BUILD.bazel`: the callers' labels become the apis; `tddy-daemon` gains both implementations. `Cargo.toml` of the callers keeps
  the packages, because an api has no Cargo package; `tddy-session-split`'s tests gain `tddy-task/contract`; `tddy-session-lifecycle` and `tddy-daemon` gain what they newly name; `Cargo.lock`.
- `bazel/acceptance/`: the labels of the three suites in `daemon-rpc.txt`,
  `flat-api-{actions-api,fs-entry-points,remote-shell-api,ssh-key-api}.txt`,
  `flat-ports-{changeset-format,sandbox-values}.txt`.
- At wrap: `tddy-automations/README.md`, `tddy-session-split/docs/module-layout.md`, the README of the wiring part.

## Decisions

- **One install for the store and its engine.** `HostAutomations::engine` makes the engine over the automations it is called on,
  so a host cannot hold a store and an engine over another one. Rejected: a second port that builds engines.
- **`tddy-daemon-rpc` still decides when the engine is built.** Its delivery ports need the handler's late-bound launch handle.
  Rejected: building the engine in `tddy-daemon`, which would make `AutomationDelivery` public and change the order.
- **The two default bodies of `AutomationPorts` go.** An api holds no behaviour. The one production implementation has both
  methods, so only a test double used the defaults. Rejected: moving them as they are.
- **The indexer answers the path, and the api holds the variable's name.** The one caller of
  `semantic_index_env` then needs no function in the api. Rejected: moving that function there.
- **The port takes the filesystem and the tasks per call,** as the function does today. Rejected: an indexer built with them, which
  could run over another registry than the start it belongs to.
- **An unwired host refuses with `NoEmbedder`.** That is the case it is: a start that asked for an index and has nothing to embed
  with. The text names the missing builder. Rejected: an `Option` field, which needs the same refusal at three call sites.
- **`index_session_worktree` stays in `tddy-session-split`.** Rejected: moving it to its one caller, `tddy-agent-launch`,
  which is over the size limit.
- **The three suites move; they are not rewritten over a fake.** They pin what the tools and the real engine do together.
- **Contract self-review:** every use of `tddy_automations` and `tddy_semantic_index` outside the two crates, `src`, `tests` and
  `whole`, was listed by grep and has a line in steps 2, 3, 5 or 7. The apis hold values, errors and port traits. `Trigger` and
  `Action` keep the pure methods they already have there. No row cascades, so no follow-up node is needed.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P24.json`, `P124.json`, `P281.json` and `P329.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
