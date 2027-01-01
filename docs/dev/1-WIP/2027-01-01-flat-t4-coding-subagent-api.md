# flat-t4 n67: coding agents as subagents behind an interface (#flat-t4 67)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-coding-subagent` gets an interface, `tddy-coding-subagent/api`: the launcher port, the values of a launch, what a host reads from
  an agent's spec, and two new ports, `ApprovalRouting` and `CodingAgentSessions`.
- The files of a headless conversation become a library part, `tddy-coding-subagent/headless-files`.
- `tddy-session-agents`, `tddy-session-lifecycle` and `tddy-daemon-rpc` name these two only. `tddy-daemon` installs the implementation.
- No behaviour changes, and no RPC.

## Rows cut

| Row | From | To |
|---|---|---|
| P127 | `tddy-daemon-rpc` | `tddy-coding-subagent` |
| P259 | `tddy-session-agents` | `tddy-coding-subagent` |
| P285 | `tddy-session-lifecycle` | `tddy-coding-subagent` |

These are all the rows of `tddy-coding-subagent`.

## How large it is

By grep for `tddy_coding_subagent` on `2ec3cf22d`, comments left out:

| Crate | `src/` | `tests/` |
|---|---|---|
| `tddy-session-agents` | `agent_host_callbacks.rs`, `coding_agent.rs`, `session_agent_roster.rs`, `usage_registration.rs` | none |
| `tddy-session-lifecycle` | `coding_agent_launcher.rs` and its `acp.rs`, `headless.rs`, `headless_tests.rs`; `connection_service/` `svc_agent_host_ports.rs`, `svc_host_builders.rs`, `svc_host_groups.rs` | 3 suites |
| `tddy-daemon-rpc` | `exec_tool.rs`, `catalog/subagent_row.rs`, `test_util.rs` | 9 suites |

Wiring-level suites that name it: seven files of `tddy-daemon-rpc/whole/wiring-tests`, one of `tddy-session-agents/whole/wiring-tests`.
`tddy-daemon-rpc/whole/worktree-tests` lists the dependency and no file of it names the crate: the entry goes.

`with_coding_agent_launcher` is called in five places: `mount_host.rs`, `tddy-daemon-rpc/src/test_util.rs` (two), and, in
`tddy-daemon-rpc/whole/wiring-tests`, `conversation_host/mod.rs` and `headless_failed_open_leaves_nothing_behind.rs`. #1666 adds a
sixth, in `coding_subagent_acceptance.rs`.

## Boundaries

- Classes touched: `tddy-coding-subagent/api` (interface, new); `tddy-coding-subagent/headless-files` (library, new); `tddy-coding-subagent`,
  `tddy-session-agents`, `tddy-session-lifecycle`, `tddy-daemon-rpc` (deep modules); `tddy-daemon` (wiring);
  `tddy-daemon-rpc/whole/coding-agent-tests` (wiring, tests only, new); three other `whole/wiring-tests` parts.
- Edges gained:
  - `tddy-coding-subagent/api` → `tddy-agent-backend/api`, `tddy-coding-agent-specs/api`, `tddy-discovery/api`, `tddy-usage/api`. None of
    these names `tddy-coding-subagent`, so there is no circle.
  - `tddy-coding-subagent/headless-files` → `tddy-fs/contract`.
  - `tddy-session-agents`, `tddy-session-lifecycle` → `tddy-coding-subagent/api` and `/headless-files`; `tddy-daemon-rpc` → `/api`.
  - `tddy-daemon` (wiring) → `tddy-coding-subagent`, `tddy-agent-backend`.
- It adds no edge from a deep module to the implementation of another, and it adds no allowlist row. No external crate is new.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto.
- **Frozen:** `permission_frames_acceptance.rs`. It is in `packages/tddy-coding-subagent/whole/wiring-tests/tests/` today. Its imports
  (`AnsweredBy`, `CodingAgentSession`) and its call of `no_launch_hooks` keep their paths, so **the file does not change at all**.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-coding-subagent` | 1,486 / 854 | 1,150 / 600 |
| `tddy-coding-subagent:api` | none | 380 / 12 |
| `tddy-coding-subagent/headless-files` | none | 100 / 325 |
| `tddy-session-agents` | 7,158 / 3,114 | 7,150 / 3,114 |
| `tddy-session-lifecycle` | 20,516 / 36,783 (over the limit) | 20,515 / 36,100 |
| `tddy-session-lifecycle/whole/wiring-tests` | 0 / 6,484 | 0 / 7,200 |
| `tddy-daemon-rpc` | 27,194 / 22,447 (over the limit) | 27,165 / 18,970 |
| `tddy-daemon-rpc/whole/coding-agent-tests` | none | 0 / 3,550 |
| `tddy-daemon-rpc/whole/wiring-tests` | 0 / 21,575 (over the limit) | the same |

Treatment: none needed. The node takes no target over the limit, and the two deep modules that are over it shrink.

## Placement

**Streak:** `#flat-t4`, node 67
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/coding-subagent-api`
**Why standalone:** its need, n55 (#1618, `tddy-coding-agent-specs/api`), is on `master`.

## Dependencies

It compiles on `master` with no open PR. **It starts after #1666 lands**, since that PR rewrites lines this one replaces.

Overlap with #1666 (`ba02d28b2`):

| File | #1666 | This node |
|---|---|---|
| `tddy-session-agents/src/coding_agent.rs` | `tddy_discovery::` paths in the two start functions, in `open_coding_agent_session` and in `coding_agent_defs_from` | replaces the two start functions; paths |
| `tddy-session-agents/src/agent_host_callbacks.rs` | field and method `model_loops` | `CodingAgentStarter`, `approval_routes` |
| `tddy-session-agents/BUILD.bazel` | the `tddy-discovery` line | the `tddy-coding-subagent` line |
| `tddy-session-lifecycle`: `handler_state.rs`, `svc_host_builders.rs`, `svc_host_groups.rs` | `with_model_loops` and its field | the launcher and the approval routes beside it |
| `tddy-daemon/src/runtime/mount_host.rs` | a line directly above `.with_coding_agent_launcher(…)` | that call and `approval_routes` |
| `tddy-daemon-rpc/tests/coding_subagent_acceptance.rs` | builds its host with `with_model_loops` | **moves the file** to the new part |
| `Cargo.lock` | yes | yes |

#1666 touches no production file of `tddy-daemon-rpc`; there the overlap is that one suite. Its changelog says two suites of
`tddy-daemon-rpc` name `tddy-discovery`'s implementation over row P133; after this node it is one.

| Other PR | Files expected to overlap |
|---|---|
| #1655 (n37b) | `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs`; `BUILD.bazel` and `Cargo.toml` of `tddy-session-lifecycle`, its `whole/wiring-tests`, `tddy-daemon-rpc` and its `whole/worktree-tests`; `bazel/acceptance/*.txt`; `Cargo.lock` |
| #1664 (n64b, planned) | `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs` |
| #1665 (n44, planned) | `handler_state.rs`, `Cargo.lock` |

Waiting for this node: n73 (`session-agents-api`).

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P127.json`, `P259.json` and `P285.json` are deleted. `guard_test` was run and fails on exactly those edges.
- No stubs are pushed.

## Green wave

After #1666. One lane.

## Plan

### 1. `tddy-coding-subagent/api`

`tddy_rust_api(crate_name = "tddy_coding_subagent")`, crates `serde_json`, `tokio`, proc macro `async-trait`; `has_api = True` on the crate.
Everything in the first table moves with its text and its docs unchanged.

| Module | Items, as they are today |
|---|---|
| `launcher` | `TDDY_TOOLS_SERVER`, `TDDY_TOOLS_MCP_ARG`, `CONVERSATION_ID_ENV`, `SESSION_TOKEN_ENV`; `enum AgentTransport { Command(AcpAgentCommand), Stream(UnixStream) }`; `struct LaunchedAgent { pub transport: AgentTransport, pub hooks: PreparedAcpHooks }`; `fn no_launch_hooks() -> PreparedAcpHooks`; `struct CodingAgentLaunch { def, session_id, session_os_user, worktree, managed, session_token, conversation_id, session_dir }` with its redacting `Debug`; `trait CodingAgentLauncher` with its six methods and their defaults |
| `catalog` | `struct CodingAgentDef { name, label, harness, model, provider_account }`; `fn coding_agent_defs_from(registry: &dyn CodingAgents, profiles: &[HarnessProfile], allowed_agent_ids: &[(String, Option<String>)]) -> Vec<CodingAgentDef>` |
| `transports` | `enum Transport`, `enum PermissionPolicy`; `fn transport_of_spec(spec: &CodingAgentSpec) -> Option<Transport>`; `fn permission_policy_of_spec(spec: &CodingAgentSpec) -> Option<PermissionPolicy>`; `fn transport_and_policy_wire_of_spec(spec: &CodingAgentSpec) -> (String, String)`; its unit test |
| `confinement` | `enum Confinement`; `fn confinement_of_spec(spec: &CodingAgentSpec) -> Confinement`; `fn refuse_unless_spec_confinable(spec: &CodingAgentSpec, managed: bool, confinable: &[&str]) -> Result<(), String>`; `fn confinable_acp_agents(registry: &dyn CodingAgents) -> Vec<String>`; `fn refuse_unless_registry_confinable(registry: &dyn CodingAgents, harness: &str, managed: bool) -> Result<(), String>` |
| `sessions` | `struct UsageReading { pub section: UsageSection, pub ctx: UsageContext, pub usage: Arc<dyn UsageAccounting> }`. Its `totals` is called by the session only: it stays there, as a function |

New, in `approvals` and `sessions`:

```rust
/// A request parked until it is answered: the id it is named by, and where its answer arrives.
pub struct ParkedRequest {
    pub request_id: String,
    pub decided: tokio::sync::oneshot::Receiver<PermissionDecision>,
}

/// Where a conversation's permission requests wait for an answer.
pub trait PermissionParking: Send + Sync {
    fn park(&self, request: PermissionRequest) -> ParkedRequest;
    /// Whether the request was parked.
    fn cancel_request(&self, request_id: &str) -> bool;
    fn cancel_pending(&self);
}

/// Which headless conversation an approval is for, and which caller may ask for it.
#[async_trait]
pub trait ApprovalRouting: Send + Sync {
    fn register_launch(&self, conversation_id: &str, session_id: &str, session_token: &str);
    fn register_permissions(&self, conversation_id: &str, permissions: Arc<dyn PermissionParking>);
    fn remove(&self, conversation_id: &str);
    async fn request(
        &self,
        conversation_id: &str,
        session_id: &str,
        session_token: &str,
        tool_name: &str,
        input: &serde_json::Value,
    ) -> Result<bool, String>;
}

/// An open conversation with a coding agent.
pub trait CodingAgentConversation: SubagentSession {
    /// What approvals for this conversation park on.
    fn permission_parking(&self) -> Arc<dyn PermissionParking>;
    fn report_usage_from(&mut self, reading: UsageReading);
}

/// What an ACP conversation is opened with, once its agent is launched.
pub struct AcpConversationOpening {
    pub agent: LaunchedAgent,
    pub session: OpenSession,
    pub model: String,
}

/// Opens a coding agent's conversation.
#[async_trait]
pub trait CodingAgentSessions: Send + Sync {
    fn headless(&self, command: HeadlessCommand, model: String) -> Box<dyn CodingAgentConversation>;
    async fn open_acp(
        &self,
        opening: AcpConversationOpening,
    ) -> Result<Box<dyn CodingAgentConversation>, AcpOpenError>;
}
```

### 2. `tddy-coding-subagent/headless-files`

Crate `tddy-coding-subagent-headless-files`, class `library`, as `tddy-usage/records` is. From `launcher.rs`, unchanged: `HEADLESS_DIR`,
`HEADLESS_OWNER_FILE`, `HEADLESS_WRITTEN_FILES`, and

```rust
pub fn headless_conversation_dir(tddy_data_dir: &Path, conversation_id: &str) -> PathBuf
pub fn claim_headless_conversation_dir_on(fs: &dyn Fs, dir: &Path, daemon_instance_id: &str) -> io::Result<()>
pub fn record_written_files_on(fs: &dyn Fs, dir: &Path, files: &[PathBuf]) -> io::Result<()>
pub fn remove_recorded_files_on(fs: &dyn Fs, dir: &Path) -> io::Result<Vec<PathBuf>>
pub fn close_headless_conversation_on(fs: &dyn Fs, tddy_data_dir: &Path, conversation_id: &str) -> io::Result<Vec<PathBuf>>
pub fn sweep_headless_dirs_on(fs: &dyn Fs, tddy_data_dir: &Path, daemon_instance_id: &str) -> io::Result<Vec<String>>
```

`sweep_headless_dirs.rs`, `headless_sweep_isolation.rs` and `headless_written_files.rs` move with them, and the part gets an `fs_port.rs` of
its own. `tddy-coding-subagent` does not re-export them, and drops `tddy-fs-contract`, which nothing else in it uses.

Registered in the root `Cargo.toml`, both lists of the root `BUILD.bazel`, `crates.json` and `Cargo.lock`.

### 3. The implementation

- `ApprovalRoutes` keeps `Default` and `with_timeout`; its four other public methods become `impl ApprovalRouting`. A route holds
  `Arc<dyn PermissionParking>`.
- `ParkedPermissions`: `park` (private to the crate today), `cancel_request` and `cancel_pending` are `impl PermissionParking`. The inherent
  `cancel_request` and `cancel_pending` stay, since suites of the crate call them.
- `CodingAgentSession`: `impl CodingAgentConversation`. Its constructors and `with_usage_reading` stay.
- New, `src/session/driven_sessions.rs`:

```rust
/// Conversations over the drivers it is given, each with permission requests of its own.
pub struct DrivenCodingAgentSessions { drivers: Arc<dyn ConversationDrivers> }
impl DrivenCodingAgentSessions { pub fn new(drivers: Arc<dyn ConversationDrivers>) -> Self }
```

  `open_acp` is what `start_acp_session` does today from `ParkedPermissions::default()` on: one handle is given to the driver and to the
  session, `open_spawned` or `open_relayed` by the transport, then `CodingAgentSession::with_conversation(…, Some(hooks))`. `headless` is
  `CodingAgentSession::over(drivers.headless(command), model)`.
- `lib.rs` re-exports its interface, as the guide has it, so the crate's own suites keep their paths.
- `tests/no_agent_names.rs` scans `src/` and asserts that `src/launcher.rs`, `src/confinement.rs` and `src/transports.rs` are among the
  files. It must scan `api/` too and assert the new paths; otherwise it fails, or scans nothing that matters.

### 4. `tddy-session-agents`

- `CodingAgentStarter { launcher: Arc<dyn CodingAgentLauncher>, sessions: Arc<dyn CodingAgentSessions> }`: `drivers` goes, since the
  sessions hold them.
- `start_coding_agent_session(starter, launch, coding_agents) -> Result<Box<dyn CodingAgentConversation>, Status>`. The order stays: MCP
  servers, session meta, launch, open. The words of a refusal stay too: "could not start" for a `Command` and "could not reach" for a
  `Stream` is read from the transport before the agent is handed over.
- `open_coding_agent_session`: `report_usage_from` in place of `with_usage_reading`, after the start, as now. A headless conversation
  registers `session.permission_parking()`.
- `AgentHostCallbacks::approval_routes(&self) -> Option<Arc<dyn ApprovalRouting>>`, default `None`.
- `conversation_closed` calls `close_headless_conversation_on` of the library part.
- `session_agent_roster.rs`, `usage_registration.rs`: paths.

### 5. `tddy-session-lifecycle`

- `with_coding_agent_launcher(self, launcher: Arc<dyn CodingAgentLauncher>, sessions: Arc<dyn CodingAgentSessions>) -> Self`. `HostInstalls`
  holds the `CodingAgentStarter`; `handler_state.rs` clones it, and no longer builds `LocalConversationDrivers` through `tddy-core`.
- `with_approval_routes(self, routes: Arc<dyn ApprovalRouting>) -> Self` and `approval_routes(&self) -> Option<Arc<dyn ApprovalRouting>>`, on
  the host; the same builder on `DaemonCodingAgentLauncher`.
- `coding_agent_launcher.rs`, `acp.rs`, `headless.rs`: paths, to the interface or the library part.
- `headless_tests.rs`, `a_headless_plan_whose_mcp_config_cannot_be_written_leaves_no_approval_route`: asks a double of `ApprovalRouting` that
  keeps the conversations registered and not removed, and asserts that there are none. The rest of the file: paths.

### 6. `tddy-daemon-rpc`

- `exec_tool.rs`: `Option<Arc<dyn ApprovalRouting>>`, and `with_approval_routes(self, routes: Arc<dyn ApprovalRouting>)`. `exec_tool/ports.rs`
  does not change.
- `catalog/subagent_row.rs`: paths.
- `test_util.rs` loses `test_service_with_coding_agent_launcher` and `signing_test_service_with_coding_agent_launcher`. Only suites that
  move call them; they go to the new part, as `tests/coding_agent_host/mod.rs`, and install `DrivenCodingAgentSessions`.

### 7. `tddy-daemon`

In `mount_host.rs`:

```rust
let approval_routes: Arc<dyn ApprovalRouting> = Arc::new(tddy_coding_subagent::ApprovalRoutes::default());
// …
.with_coding_agent_launcher(launcher, Arc::new(DrivenCodingAgentSessions::new(Arc::new(
    LocalConversationDrivers::new(Arc::new(tddy_fs::DiskFs)),
))))
```

`LocalConversationDrivers` is named from its owner, `tddy_agent_backend::backend::conversation_drivers`.

### 8. Suites

| Suite | Today | Becomes |
|---|---|---|
| `cancel_actor_is_authenticated_acceptance`, `cancel_actor_principal_acceptance`, `cancel_records_refusal_acceptance`, `coding_subagent_acceptance`, `defer_permission_wire_acceptance`, `main_agent_withdrawal_acceptance`, `waiting_state_record_acceptance` | `tddy-daemon-rpc/tests` | `tddy-daemon-rpc/whole/coding-agent-tests`: each opens a real conversation |
| `exec_tool_approval_route`, `exec_tool_approval_release_on_disconnect` | `tddy-daemon-rpc/tests` | the same part: each uses the real routes and parked permissions |
| `acp_agents_from_spec_acceptance` | `tddy-session-lifecycle/tests` | `tddy-session-lifecycle/whole/wiring-tests`: it builds a `CodingAgentSession` |
| `headless_subagents_from_spec_acceptance`, `headless_claude_subagent_from_spec_acceptance` | `tddy-session-lifecycle/tests` | stay; paths |
| `conversation_host/mod.rs`, `headless_failed_open_leaves_nothing_behind` | `tddy-daemon-rpc/whole/wiring-tests` | stay; pass the sessions |
| `approval_round_trip_through_the_tool_client` and the clone placement suites | the same | stay; imports only where the compiler asks |
| `headless_coding_agent_opens_as_a_headless_conversation` | `tddy-session-agents/whole/wiring-tests` | stays; its `a_starter` passes the sessions |

- No assertion changes in a suite that moves.
- `Arc::clone(&x)` does not turn an `Arc<ApprovalRoutes>` into an `Arc<dyn ApprovalRouting>`; `x.clone()` does. The same holds for
  `ParkedPermissions`. Suites that call a method of the port import the trait.
- The new part starts the stub agent, so its `test_bins` has `tddy-acp-stub`. Check by running whether a suite needs `tddy-tools` or
  `tddy-sandbox-runner`, which the crate stages for all its suites today.
- Eleven lists in `bazel/acceptance/` name targets that move: `daemon-kernel`, `daemon-rpc`, `flat-api-actions-api`,
  `flat-api-fs-entry-points`, `flat-api-remote-shell-api`, `flat-api-ssh-key-api`, `flat-deps-fs-workflow-recipes`,
  `flat-ports-changeset-format`, `flat-ports-discovery-vocabulary`, `flat-ports-sandbox-values`, `session-lifecycle`.

### 9. New tests

In `tddy-coding-subagent/tests`, over a double of `ConversationDrivers`:

- The handle an ACP agent is opened with is the one its conversation parks on: a request the driver asks is the one
  `permission_parking()` cancels.
- A `Command` is opened with `open_spawned` and a `Stream` with `open_relayed`, and a failed open passes its `AcpOpenError` on.

### 10. Docs

`packages/tddy-coding-subagent/docs/architecture.md`, `packages/tddy-session-agents/docs/session-agent-roster.md`,
`packages/tddy-session-lifecycle/docs/coding-agent-launcher.md` and `module-layout.md`; a `README.md` in each new part; the comment of
`tddy-coding-agent-specs/src/slots/mod.rs` that names `record_written_files`. Four open TODOs name files that move: `2026-10-24-coding-agent-native-tool-withdrawal-is-not-live-verified`,
`2026-10-25-start-up-headless-sweep-call-is-untested`, `2026-10-25-headless-sweep-cannot-tell-two-hostname-daemons-apart`,
`2026-11-11-shared-acp-conversation-usage-untapped`.

### Tests to run before a push

`bazel test` on `:all` of `tddy-coding-subagent`, its `api`, `headless-files` and `whole/wiring-tests` (with
`test-permission_frames_acceptance`, unchanged); `tddy-session-agents` and its `whole/wiring-tests`; `tddy-session-lifecycle` and its
`whole/wiring-tests`; `tddy-daemon-rpc`, `whole/coding-agent-tests` and `whole/wiring-tests`; `tddy-daemon`. By name, too:
`//tools/flat-dependencies:all`, `//packages/tddy-daemon:test-test_placement`, `//packages/tddy-daemon:test-unbundle_endpoint`. The large
packages go in batches of about 10 targets.

## Decisions

- **Sessions are opened through a factory port that holds the drivers.** The session and the driver must share one permission handle, and
  the handle is made before the agent is opened. Behind one call, no caller sees it. The alternative, a port that makes the handle and a
  second one that takes it back, would need a downcast in the implementation.
- **The launcher and the sessions are installed together.** One cannot be used without the other, which the doc of `CodingAgentStarter`
  says already. One builder with two arguments changes six calls and leaves no half-wired host to refuse.
- **What is read from a spec goes into the interface, as functions over its values.** They keep nothing and do no I/O. They cannot be a
  library: their arguments are types of `tddy-coding-agent-specs/api`, and a library may not name an interface. A port for them would
  have to reach every free function that lists, attaches or admits an agent, for a second implementation nobody needs. #1666 places
  `refuse_blank_system_prompt` in `tddy-discovery/api` on the same ground. **This is the point to challenge in review:**
  `coding_agent_defs_from` and the `refuse_…` functions are the nearest to behaviour.
- **The headless files are a library, not a port.** They are the layout of a directory two modules read and write, over the `Fs` port
  they are handed. `tddy-usage/records` has the same form and class.
- **`ApprovalRoutes` is a port.** It keeps state, so it cannot be in an interface.
- **Nine suites get a part of their own.** `tddy-daemon-rpc/whole/wiring-tests` is over the limit for tests, and `whole/worktree-tests` would
  reach it with them.
- **Nothing is left out.** No row is a cascade of its own.
- **Self-review of the contract (2027-01-01):** commit 2 deletes three files. `guard_test` then names `tddy-daemon-rpc`, `tddy-session-agents`
  and `tddy-session-lifecycle`, each to `tddy-coding-subagent`, and no other edge; the three other targets of `//tools/flat-dependencies`
  pass. Each name the three crates take from the implementation has an end in steps 1 to 8. The signatures of the new ports were written
  by reading the code and were not compiled: `/green` may adjust them, and records it here.

## TODO

- [ ] Rebase onto `master` after #1666; repeat the greps of _How large it is_.
- [ ] Steps 1 and 2, with the suites that move with them.
- [ ] Steps 3 to 7.
- [ ] Step 8: the new part and the other suites.
- [ ] New tests, manifests, acceptance lists, docs; `lines.py`, and the numbers corrected here.
- [ ] Guard green with the three rows gone.
