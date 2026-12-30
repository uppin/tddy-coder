# flat-t4 n32: the last callers of the task registry hold the `Tasks` port (#flat-t4 32)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-agent-launch`, `tddy-daemon-sandbox`, `tddy-host-service` and `tddy-session-lifecycle` stop
  depending on `tddy-task`. They name its api, its handle, terminal and idle libraries, and take the
  registry as `Arc<dyn Tasks>` or `&dyn Tasks`.
- `Tasks` gains one method, `forget`. Dismissing a session start needs it.
- `tddy-task/api` gains one port, `LoggedProcesses`: the task body that runs a program. A library does no
  I/O, so `LoggedProcess`' body cannot move to one.
- The session host takes its registry from its session manager. It no longer builds one by default.
- No behaviour changes in the daemon.

## Rows cut

P424 `tddy-agent-launch` -> `tddy-task`, P468 `tddy-daemon-sandbox` -> `tddy-task`,
P476 `tddy-host-service` -> `tddy-task`, P532 `tddy-session-lifecycle` -> `tddy-task`.

No row of the node is left out. After this node no allowlist row points to `tddy-task`.

## Boundaries

- New edges: the four crates -> `tddy-task/api`, `/handle`, `/terminal`, `/idle` as each needs, and
  `/contract` for tests. All are interfaces, libraries or a contract.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- `TaskStore`, `restore_kept`, retention, the cap and the kill escalation stay behind the port, in `tddy-task`.
- Out of scope: every other row of the four crates.
- Size (`lines.py`, production / tests): `tddy-agent-launch` 35,984 / 20,987, `tddy-session-lifecycle`
  19,799 / 48,774, `tddy-host-service` 11,152 / 8,358, `tddy-daemon-sandbox` 4,967 / 1,909, `tddy-task`
  841 / 3,022. The first three are over the limit and get type, path and parameter changes only.
  Treatment: none.

## Prerequisites

- [Split order of the packages over 10,000 lines](../todo/2026-12-25-flat-dependencies-split-order.md):
  during. No split here.
- [heavy-params: dial_and_bridge](../../../packages/tddy-daemon-sandbox/docs/code-issues/heavy-params-jail-host-bridge-dial-and-bridge.md):
  one parameter changes type, the count does not. Not absorbed.
- Over-budget files that change a line or two, re-measured at wrap: `agent_token_renewal.rs`,
  `terminate_task.rs`, `session_coordinate_handlers.rs`, `start_request_checks.rs`,
  `cli_session_worktree.rs` (`tddy-agent-launch`), `mount_host.rs` (`tddy-daemon`, loses 4 lines).

## Placement

**Streak:** `#flat-t4`, node 32
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/task-registry-injection`
**Why standalone:** its one need, #1589, is on master.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1471 (merged) | `Tasks`, `TaskBody`, `MemTasks`, the handle library | holds the port, adds `forget` | change the other methods |
| #1540 (merged) | six callers and `index_session_worktree` on the port | passes `&dyn Tasks` on | touch those callers |
| #1589 (merged) | `tddy-host-service/api` | nothing; it was text overlap | change that api |

Overlap with open PRs. Whoever lands second rebases:

- #1598 (n26, usage, ready): `BUILD.bazel` and `Cargo.toml` of `tddy-agent-launch` and
  `tddy-session-lifecycle`, `handler_state.rs`, `svc_host_builders.rs`, `sandbox_tab_support/mod.rs`,
  `mount_host.rs`.
- #1602 (n59, worktree and changeset ports, ready): `mount_host.rs`.
- #1605 (n37, recipes, draft): plans to edit the manifests of `tddy-session-lifecycle` and its
  `test_util.rs`, `session_list_feed_ports.rs`, `mount_host.rs`.
- #1608 (n65, kernel sockets, draft): plans to edit the manifests of `tddy-agent-launch` and
  `tddy-session-lifecycle`, `handler_state.rs`, `session_coordinate_handlers.rs`,
  `cli_session_worktree.rs`, `start_request_checks.rs`, `svc_start_session_core.rs`,
  `svc_ensure_project_home.rs`.
- #1564 (host tests cannot skip): `action_sandbox_acceptance.rs`, at its path before the move.

#1609 (n56) shares no file of these crates.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P424.json`, `P468.json`, `P476.json` and `P532.json`, so
`guard_test` fails on exactly those four edges until `/green` cuts them. No stub code. Do not merge before
`/green`.

## Green wave

**Wave:** 1, ready now. Best after #1598 and #1602, which are ready and share files.
**Greenable independently:** yes.
**Blocks:** no node.

## Plan

### 1. `Tasks::forget`: `tddy-task/contract/src/port.rs`

```rust
/// Remove a task and, for a kept task, its stored record and log, so a restart does not restore it.
async fn forget(&self, id: &TaskId) -> Result<(), tddy_task_handle::task_log::TaskLogError>;
```

- `TaskRegistry` delegates to its inherent method of the same signature.
- `MemTasks` removes the task and sends `Removed`, as the registry without a store does. A unit test
  beside the fake's others covers it.
- These are the only two implementations of `Tasks`.

### 2. `LoggedProcesses`: `tddy-task/api/logged_process.rs`

```rust
/// One program to run as a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedProcess {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Start from an empty environment.
    pub env_clear: bool,
    pub env: Vec<(OsString, OsString)>,
    pub cwd: Option<PathBuf>,
}

/// Makes the task body that runs a program and streams its output lines into the task's log.
pub trait LoggedProcesses: Send + Sync {
    fn body_of(&self, process: LoggedProcess) -> Box<dyn TaskBody>;
}
```

- The struct moves as it is. `tddy-task` keeps the behaviour: a private body around the value implements
  `TaskBody` with today's code, and `pub struct OsLoggedProcesses` implements the port.
- `tddy-task/tests/task_log_acceptance.rs`: its `spawn_logged` helper goes through `OsLoggedProcesses`.

### 3. Where each item is named

| Item | Becomes |
|---|---|
| `Tasks`, `TaskBody`, `TaskFilter`, `TaskState`, `TaskRegistryEvent`, `TaskHandle`, `TaskId`, `TaskSpec`, `TaskStatus`, `TaskLabels`, `TaskContext`, `TaskChannel`, `TaskLog`, `ChannelKind`, `Retention`, `LABEL_HOST`, `ChildExit`, `ExitReceiver`, `exit_channel` | `tddy_task_api::api` |
| `LogLine`, `LogStream`, `LogTag`, `GrepQuery`, `TaskLogError`, `MAX_READ_LINES` | `tddy_task_handle::task_log` |
| `TerminalCapture`, `CaptureRecording`, `RECORDING_INTERVAL` | `tddy_task_terminal` |
| `IdleTimeoutTracker` | `tddy_task_idle` |
| `CancellationToken` | `tokio_util::sync`, its owner |
| `TaskRegistry` in production | `dyn Tasks` |
| `TaskRegistry` in tests | `tddy_task_contract::MemTasks` |

A `registry.spawn(body, kind, session_id, channels)` becomes
`spawn_with(Box::new(body), TaskSpec { kind, session_id, channels, ..Default::default() })`. Both build
the same handle: no labels, default retention, no log.

### 4. `tddy-daemon-sandbox` (P468)

Signatures that change:

```rust
impl TaskServiceImpl { pub fn new(registry: Arc<dyn Tasks>, user_resolver: SessionUserResolver) -> Self }
impl ActionServiceImpl { pub fn new(fs, registry: Arc<dyn Tasks>, catalog, user_resolver, ports, runtime) -> Self }
impl SandboxRuntime { pub async fn spawn(fs, registry: &dyn Tasks, spec, session_id, ports) -> Result<Arc<TaskHandle>, String> }
pub async fn spawn_sandbox_action(fs, registry: &dyn Tasks, spec, session_id, ports) -> Result<Arc<TaskHandle>, String>
// dial_and_bridge and dial_and_bridge_with_egress: `task_registry: Arc<dyn Tasks>`
pub(crate) struct ToolCall<'a> { /* … */ pub registry: &'a dyn Tasks }
pub(crate) struct DaemonToolHandler { /* … */ pub(crate) task_registry: Arc<dyn Tasks> }
```

- The registry: `task_service`, `action_service`, `sandbox_runtime`, `sandbox_action` (`spawn` becomes
  `spawn_with`), `conversation_tool`, `jail_host_bridge`; the test module of `sandbox_session`.
- Paths only: `task_view`, `jail_exit_watch` and its tests, `sandbox_session`,
  `sandbox_session_liveness_tests`, `jail_test_support`, `main_recording`; `tests/jail_main_recording`,
  `tests/jail_terminal_snapshot_acceptance`.
- `MemTasks`: `tests/task_service_log_acceptance`, `tests/task_service_peer_cancel`, `sandbox_session`'s
  tests.

### 5. `tddy-agent-launch` (P424)

Signatures that change:

```rust
pub struct LaunchSessions { /* … */ pub task_registry: Arc<dyn Tasks> }
pub struct RegistryStartLister { pub registry: Arc<dyn Tasks>, /* … */ }
pub fn spawn_start_nudger(feed: &Arc<SessionListFeed>, registry: Arc<dyn Tasks>)
pub async fn cancel_session_token_file_renewal(registry: &dyn Tasks, session_id: &str)
pub async fn spawn_termination(task_registry: &dyn Tasks, session_id, cause, body) -> Arc<TaskHandle>
pub(crate) struct TokenRenewalSite { pub(crate) registry: Arc<dyn Tasks>, /* … */ }
pub(crate) async fn semantic_index_env(fs, tddy_data_dir, task_registry: &dyn Tasks, start, progress)
// opencode_cli_spawn/session_start.rs: `pub task_registry: &'a dyn Tasks`
```

- `launch_ports.rs` holds the field. Its uses: `session_start_dismiss` (`get_by_str`, `forget`), `session_coordinate_handlers`
  (`spawn_with`, the lister), `start_request_checks` (`cancel_task`), `session_list_feed_ports`,
  `agent_token_renewal`, `cli_branch_starts`, `opencode_cli_spawn`, `jail_launch`, `tab_jail_launch`,
  `svc_index_workspace_worktree`, `svc_signal_delete_session`, `svc_start_sandboxed_cli_harness_session`.
  `Arc::new(self.task_registry.clone())` becomes a clone of the `Arc`.
- Paths only: `cli_resume_token`, `clone_stopper`, `harness_profile_request`, `operator_start`,
  `remote_agent_launch`, `project_cloner`, `start_deadline`, `tool_process_tab`, `start_vault_unlock`,
  `svc_ensure_project_available_for_start`, `start_task_log`, `start_task`, `svc_ensure_project_home`,
  `svc_start_session_core`, `start_key_unlock`, `terminate_task/exit`,
  `opencode_cli_spawn/harness_followers`; the unit tests of `split_session_pointers` and
  `cli_session_pointer`.
- `MemTasks`: `agent_token_renewal_tests`, `tests/agent_token_file_renewal`, `tests/session_list_starts`,
  `tests/termination_capture`, `tests/termination_waits_for_exit`.
- Paths only in tests: `start_task_log_lines`, `target_shell_tab_acceptance`, `session_start_deadline`,
  `start_vault_unlock_acceptance`, `target_key_passphrase_acceptance`,
  `peer_vault_unlock_end_to_end_acceptance`, `start_key_unlock_acceptance`.

### 6. `tddy-session-lifecycle` (P532)

```rust
impl DaemonSessionHost {
    pub fn task_registry(&self) -> Arc<dyn Tasks>   // was TaskRegistry
    // with_task_registry(self, TaskRegistry) goes
}
impl LocalExecTools { pub fn new(task_registry: Arc<dyn Tasks>, /* … */) -> Self }
impl DaemonTerminalSessionStore { pub fn with_termination(self, registry: Arc<dyn Tasks>, grace: Duration) -> Self }
```

- `DaemonSessionHost::new` sets `task_registry: cli_manager.tasks()` in place of `TaskRegistry::new()`. Its
  parameters do not change, so its more than 130 callers do not either.
- The registry: `connection_service`, `svc_host_builders`, `handler_state`, `local_exec_tools`,
  `terminal_session_adapter`, `svc_terminal_ports`, `svc_shutdown_terminations`, `svc_close_session`
  (`spawn` becomes `spawn_with`), `svc_freeze_watchdog`.
- Paths only: `session_dir_recorded_history`, `svc_close_session/close_task`; `tests/close_session`,
  `tests/session_start_deadline_acceptance`, `tests/start_cancel_acceptance`, `tests/freeze_watchdog`,
  `tests/remote_target_session_acceptance`, `tests/start_task_log_acceptance`,
  `tests/session_list_starts_acceptance`, `tests/shutdown_terminations`, `tests/deleted_jail_recording`,
  `tests/agent_terminal_history_recording_acceptance`,
  `tests/agent_terminal_recording_launch_acceptance`, `tests/sandbox_terminal_parity_acceptance`,
  `tests/sandbox_tab_support/{mod,fake_tab_jails}`.
- `MemTasks`: `local_exec_tools_user_shell_unit_tests`, `tests/task_service_acceptance`,
  `tests/host_launch_one_call_start_acceptance`.

### 7. `tddy-host-service` (P476)

```rust
impl CoderHostLifecycle { pub fn new(host_id, workspace, credentials, api, coder_cli,
    processes: Arc<dyn LoggedProcesses>, daemon_instance_id) -> Self }   // 6 parameters to 7
impl CoderLifecycleKind { pub fn new(credentials, api, coder_cli,
    processes: Arc<dyn LoggedProcesses>, daemon_instance_id) -> Self }   // 4 to 5
```

- `coder_lifecycle::run_op` spawns `self.processes.body_of(process)`.
- Paths only: `host_lifecycle`, `service`, `service/builders`.

### 8. Callers outside the four crates

- `tddy-daemon`: `mount_host.rs` drops `.with_task_registry(…)` and its comment; `mount_entries.rs` passes
  `Arc::new(task_registry.clone())` to the two services; `coder_credential_source.rs` and
  `host_roster_wiring.rs` pass `Arc::new(tddy_task::OsLoggedProcesses)`.
- `tddy-daemon-rpc/whole/wiring-tests/tests/in_jail_conversation_acceptance.rs` and the four suites of
  `tddy-daemon-sandbox/whole/wiring-tests` wrap their registry in an `Arc`. A wiring part keeps the real one.
- No change expected in `build_context.rs`, `tddy-desktop`'s `quit_flow.rs` and `tddy-daemon-rpc`'s suites:
  they call `list`, `cancel_task` and `subscribe_list` on what `task_registry()` returns.

### 9. Suites

- **Moves** to a new part, `tddy-host-service/whole/wiring-tests` (`wiring_tests_only`):
  `coder_lifecycle_acceptance.rs`. Four of its six tests run a stub `coder` and read its output and exit
  code from the task, so they need the real body.
- **Stay, with a double** of `LoggedProcesses` in a shared `tests/` module: `host_lifecycle_rpc_acceptance`
  (asserts a task id only; its body completes at once), `host_shutdown_rpc_acceptance` and
  `coder_schedule_acceptance` (never start a program; the double panics).
- Every suite moved to `MemTasks` asserts handles, logs, events or cancels, which the fake serves. None
  asserts retention, the cap, the store or the kill escalation.

### 10. Manifests, lists and docs

- `BUILD.bazel` of the four crates: `//packages/tddy-task` becomes the parts each uses; `tddy-task/contract`
  joins their `dev_deps` (`tddy-host-service` included).
- `Cargo.toml` of the four crates and `Cargo.lock`: the parts, and `tokio-util` 0.7 for `tddy-agent-launch`
  and, for tests, `tddy-session-lifecycle`. The workspace has that crate already. `tddy-task` stays in the
  manifests, because an api has no Cargo package.
- The new part: `Cargo.toml`, `BUILD.bazel`, `README.md`, the root `Cargo.toml` and `BUILD.bazel` lists,
  `crates.json`.
- The moved suite's label in `bazel/acceptance/`: `daemon-kernel.txt`, `flat-deps-fs-worktree-service.txt`,
  `flat-api-credentials-values.txt`, `flat-api-ssh-key-api.txt`, `flat-api-service-interface.txt`,
  `flat-api-remote-shell-api.txt`, `flat-ports-kernel-peers.txt`.
- At wrap: `tasks-port.md`, `task-log.md`, `task-and-action-services.md` (it names a
  `CliSessionManager::with_task_registry` that is gone), `host-service.md`, `agent-token-renewal.md`,
  `session-service.md`, and the comments on `CliSessionManager::with_tasks`.

## Decisions

- **`forget` joins the port.** The node map says that the existing port is enough. It is not:
  `session_start_dismiss.rs` forgets a kept start. Rejected: a second trait for one method, which would put
  two handles to one registry into `LaunchSessions`.
- **A port for `LoggedProcess`, not a library part.** Its body spawns a process and reads its pipes.
  Rejected: a `spawn_process` method on `Tasks`, because every fake would then have to run programs.
- **The host takes the manager's registry.** The daemon already gives both the same one, so nothing changes
  there, and a host with a registry of its own can no longer exist. Rejected: a new constructor
  parameter (over 130 call sites for a value the manager holds), and `MemTasks` as a default (a fallback).
- **Test hosts change registry:** a host built over `CliSessionManager::new` now runs on that manager's
  `MemTasks`, where it had a `TaskRegistry` of its own. The fake does not escalate a cancel to a kill and
  evicts nothing. The suites that read `task_registry()` select tasks by kind, session or id.
- **`tokio-util` is named directly**, as 14 crates of the workspace do. Rejected: a re-export of
  `CancellationToken` from the handle library.
- **A new wiring part for one suite.** `tddy-host-service` has none, and the suite tests its behaviour.
  Rejected: `tddy-host-roster/whole/wiring-tests`, which belongs to another crate.
- **Contract self-review:** every use of `tddy_task` in the four crates, tests included, was listed by grep
  and has a place in steps 3 to 7. The registry methods they call are `spawn`, `spawn_with`, `get`,
  `get_by_str`, `list`, `list_matching`, `list_and_subscribe`, `subscribe_list`, `cancel_task` and `forget`;
  all are on the port after step 1. No row cascades, and no follow-up node is needed.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P424.json`, `P468.json`, `P476.json` and `P532.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
