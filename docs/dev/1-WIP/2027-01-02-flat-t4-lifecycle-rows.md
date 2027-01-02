# flat-t4 n79: the session host is given its exec tools and its demo VM service (#flat-t4 79)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `DaemonSessionHost` is given what runs its sessions' exec tools and what lists them. A host with none refuses, by name.
- It is given the demo VM service as a whole. The daemon builds it, from the ports it hands to the host today.
- `tddy-session-lifecycle` stops naming `tddy-tool-engine` and `tddy-demo-vm-service`, its tests included.
- The daemon behaves as before. No RPC, no message on the wire and no file on disk changes.

## Rows cut

| Row | From | To |
|---|---|---|
| P291 | `tddy-session-lifecycle` | `tddy-demo-vm-service` |
| P313 | `tddy-session-lifecycle` | `tddy-tool-engine` |

P299 of the same node is in #1686. P302 is gone from `master`, and P531 is in #1686 too.

## Every use, on `5af88dc68`

P291, all under `packages/tddy-session-lifecycle/src/connection_service`:

| Place | Use |
|---|---|
| `../connection_service.rs:62`, `:289` | re-exports `activity_hub`, `demo_vm_coordinate_handlers`, `demo_vm_service`, `DemoVmServiceImpl` |
| `../connection_service.rs:109` | the field `demo_vm_state`, a map of `DemoVmHandle` |
| `svc_host_builders/stores.rs:64-85`, `svc_host_builders.rs:68`, `:101` | the same map, built |
| `handler_state.rs:197` | `demo_vm_service_state() -> DemoVmState` |
| `svc_demo_vm_ports.rs` | `with_demo_vm(vm, demo_plans)`, `demo_vm_entry()` |
| `tests/missing_recipe_ports_acceptance.rs:303` | one test, through `demo_vm_service_state()` |

Outside the crate: `tddy-daemon/src/runtime/{mount_host.rs:335, mount_entries.rs:78, mount_socket.rs:55, tasks.rs:145}` and `tddy-daemon/tests/local_token_uds.rs:126`.

P313, in the same directory unless a path is given:

| Place | Use | Goes to |
|---|---|---|
| `daemon_rpc_handler.rs:283`, `:289` | `EXEC_TOOL_SERVICE` | `tddy_tool_engine_api::api::exec_tool`, where it is defined |
| `svc_host_builders/stores.rs:16` | installs `EngineExecTools` for the jails of the process | § 3 |
| `local_exec_tools.rs:174`, `:188` | `ToolCallRecord`, `append_tool_call_on` | the new part, § 1 |
| `local_exec_tools.rs:216-246` | `session_shell`, `RemoteShell::over`, `execute_tool_on_shell` | the ports, § 2 |
| `local_exec_tools.rs:433` | `execute_tool` | the port `ExecTools`, which exists |
| `svc_list_exec_tools_wiring.rs:15-18`, and `:259` in a test | `session_offered_catalog_for`, `with_work_and_group_session_tools_offered_to`, `with_work_tools_offered_to`, `is_stack_tool` | the port `OfferedTools`, § 2 |
| `../lib.rs:103`, `:109` | re-exports `tool_call_log`, `tool_engine` | gone; nothing outside the crate uses them |

`svc_list_exec_tools_wiring.rs` also holds a value of the engine's `SessionToolRole`, which `tddy_agent_launch::conversation_spawn::session_tool_role` returns.

## Boundaries

- One new part: `packages/tddy-tool-engine/call-log`, crate `tddy-tool-engine-call-log`, class `library`. Depends on `tddy-fs/contract`.
- Edges gained: `tddy-tool-engine/api` → `tddy-remote-shell/contract`; `tddy-session-lifecycle` and `tddy-daemon-rpc` → `call-log`;
  `tddy-daemon` (wiring) → `tddy-demo-vm-service`; the tests-only `tddy-session-lifecycle/whole/jail-tests` and `tddy-room-testkit` →
  `tddy-tool-engine`.
- Edges lost besides the two rows: `tddy-session-lifecycle` → `tddy-vm/api`.
- No external crate new to the workspace, no allowlist row, no stub.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, `tddy-daemon-sandbox`. P34 and P151 stay.

Size (`lines.py`, production / tests, without `api/` and the parts):

| Package | Before | After, about | |
|---|---|---|---|
| `tddy-session-lifecycle` | 21,181 / 34,022 | 21,150 / 34,050 | over already; neither grows nor splits it |
| `tddy-tool-engine` | 11,356 / 10,851 | 11,350 / 10,800 | over already; the log leaves, the adapters come |
| `tddy-tool-engine/call-log` | - | 65 / 145 | new |
| `tddy-demo-vm-service` | 278 / 0 | 278 / 60 | its first test |

## Placement

**Streak:** `#flat-t4`, node 79
**Unit:** standalone, one PR for both rows
**Base:** `master`
**Branch:** `feature/flat-t4/lifecycle-rows`

## Dependencies

**Build after #1686 and #1717.** Neither owns an API this needs; both rewrite lines this changes.

| PR | Overlap |
|---|---|
| #1686 (n39b) | **Needed first.** It turns `LocalExecTools::new` into `LocalExecToolsPorts`, rewrites the shell choice of `route_tool`, `stores.rs`, `svc_host_builders.rs`, `mount_host.rs`, and the `DaemonSessionHost::new` call of nearly every suite edited here |
| #1717 (n84a) | **Needed first.** It changes `start_choices` in `svc_list_exec_tools_wiring.rs` and its call in `daemon_rpc_handler.rs`; `tddy-daemon/src/runtime/tasks.rs`; `tddy-daemon-rpc/BUILD.bazel` |
| #1718 (n84b) | Six files of `tddy-daemon-rpc/src/exec_tool`: `ports`, `task_tools`, `session_messages`, `session_messages/inbox_watch`, `project_home/automations`, `project_home/caller`. Path edits on other lines. Any order: #1718 is a script that is run again |
| #1719, #1720 (n24b, n24c) | `mount_host.rs`, one builder call each; #1720 also `handler_state.rs` and `lib.rs` of the lifecycle crate. Any order |
| #1687 (n46b) | `svc_host_builders.rs`, `mount_host.rs`, and the suites that build a host. Any order |
| #1715 (n69b) | No shared source found; `Cargo.lock` and the root manifests at most |
| #1714 (n69a) | Landed, and in the base |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P291.json` and `P313.json` are deleted.
- [x] `//tools/flat-dependencies:all` with the two files deleted: `guard_test` fails on exactly these two edges (1 of its 65 tests); the other three targets pass.
- No stubs are pushed.

## Plan

### Moves

Four, each of which works with the restructure engine or by hand. By hand: recorded under _Decisions_ as "hand move (operator, 2027-01-02)".

| # | What | From | To |
|---|---|---|---|
| M1 | module `tool_call_log`, whole, with its 5 unit tests | `packages/tddy-tool-engine/src/tool_call_log.rs` | `packages/tddy-tool-engine/call-log/src/tool_call_log.rs` |
| M2 | enum `SessionToolRole`, with its derives and docs | `packages/tddy-tool-engine/src/project_home_catalogue.rs:140-151` | `packages/tddy-tool-engine/api/session_tool_role.rs` |
| M3 | 3 unit tests (§ 5) | `tddy-session-lifecycle/src/connection_service/svc_list_exec_tools_wiring.rs` | `packages/tddy-tool-engine/src/offered_tools.rs` |
| M4 | 1 test (§ 5) | `tddy-session-lifecycle/tests/missing_recipe_ports_acceptance.rs` | `packages/tddy-demo-vm-service/tests/missing_ports_acceptance.rs` |

Engine line for M1; M2 to M4 move items out of files that stay, and M3 and M4 change their set-up, so they are edits:

```json
{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-tool-engine/src/tool_call_log.rs","path":"tool_call_log"},"to":"packages/tddy-tool-engine/call-log","reexport":"none"}
```

Callers of M1, all to `tddy_tool_engine_call_log::tool_call_log::…`: `local_exec_tools.rs` (2); `tddy-daemon-rpc/src/exec_tool/ports.rs:313`, `.../project_home/caller.rs:139`, `:153`;
`tddy-daemon-rpc/tests/tool_call_log_acceptance.rs:20`. The engine itself has none.

Callers of M2, all to `tddy_tool_engine_api::api::session_tool_role::SessionToolRole`, with no re-export left at `project_home_tools`: `tddy-agent-launch/src/conversation_spawn.rs`;
`tddy-daemon-rpc/src/exec_tool/{task_tools,session_messages,session_messages/inbox_watch,project_home/automations,project_home/caller}.rs`;
`tddy-tool-engine/src/{project_home_catalogue,project_home_tools}.rs` and `tests/{conversation_spawner_scope,project_home_watch_stream_tools,session_message_tools}.rs`.

### 1. The log of tool calls

`call-log/` gets `BUILD.bazel`, `Cargo.toml`, `README.md`, `src/lib.rs` (`pub mod tool_call_log;`) and `tests/fs_port.rs`, in the form of `packages/tddy-usage/records`. Dependencies `anyhow`, `log`,
`serde`, `serde_json`, `tddy-fs-contract`; for tests `tddy-fs-testing`, `tempfile`. It joins the root `BUILD.bazel` lists, the workspace members, `crates.json` and `Cargo.lock`. The signatures do not change:

```rust
pub fn append_tool_call_on(fs: &dyn Fs, session_dir: &Path, record: &ToolCallRecord) -> anyhow::Result<()>
pub fn read_tool_calls_on(fs: &dyn Fs, session_dir: &Path) -> anyhow::Result<Vec<ToolCallRecord>>
```

### 2. The ports, in `tddy-tool-engine/api`

`ExecTools` and its `ExecToolCall` stay as they are. New, in `shell_exec_tools.rs`, `offered_tools.rs` and `session_tools.rs`:

```rust
/// One exec-tool call on a checkout that is reached through a shell.
pub struct ShellExecToolCall<'a> {
    /// The checkout's absolute path behind the shell.
    pub root: &'a str,
    pub tool_name: &'a str,
    pub args_json: &'a str,
    pub tasks: &'a dyn Tasks,
    pub session_id: &'a str,
}

/// Runs exec tools through a shell: an ssh target's, or another OS user's on this host.
#[async_trait]
pub trait ShellExecTools: Send + Sync {
    /// A failure of the shell is the outcome. The call never runs on this process's own files.
    async fn execute_over(&self, shell: Arc<dyn RemoteShell>, call: ShellExecToolCall<'_>) -> ToolOutcome;
}

/// The session whose tools are listed.
pub struct OfferedToolsQuery<'a> {
    pub fs: &'a Arc<dyn Fs>,
    pub role: SessionToolRole,
    pub choices: &'a StartChoices,
    /// Where the queues and the session's records are read. `None`: no work tool is offered.
    pub sessions_base: Option<&'a Path>,
    pub session_id: &'a str,
}

/// Why it cannot be known which tools a session is offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedToolsUnknown(pub String); // Display: the text; std::error::Error

/// Lists the exec tools a session is offered.
pub trait OfferedTools: Send + Sync {
    fn offered_to(&self, query: OfferedToolsQuery<'_>) -> Result<Vec<ToolDef>, OfferedToolsUnknown>;
}

/// What a session host runs and lists its sessions' exec tools with.
#[derive(Clone)]
pub struct SessionTools {
    pub local: Arc<dyn ExecTools>,
    pub over_shell: Arc<dyn ShellExecTools>,
    pub offered: Arc<dyn OfferedTools>,
}
```

`RemoteShell` comes from `tddy_remote_shell_contract`.

In `tddy-tool-engine/src`, implemented over the functions that exist: `EngineExecTools` also implements `ShellExecTools` (`shell::execute_tool_on_shell` over `shell::RemoteShell::over(shell, root)`); a new
`offered_tools.rs` has `EngineOfferedTools`, whose body is the `match` of today's `list_exec_tools_from_jail`; and `pub fn session_tools() -> SessionTools` joins the three.

### 3. The session host and the tools

- `HostInstalls` gains `session_tools: Option<SessionTools>`, and a new file `svc_host_builders/svc_session_tools_builder.rs` has
  `pub fn with_session_tools(mut self, tools: SessionTools) -> Self`, with `debug_assert_rpc_families_not_installed` as its neighbours have. It also runs the line that leaves `stores.rs`:
  `let _ = tddy_daemon_sandbox::install_exec_tools(Arc::clone(&tools.local));`.
- `LocalExecToolsPorts` (from #1686) gains `session_tools: Option<SessionTools>`.
- `local_exec_tools.rs`:

| Call | Today | Becomes |
|---|---|---|
| a session with an `ssh_config_host` | `session_shell(…)`, `execute_tool_on_shell` | `over_shell.execute_over(ssh_shells.ssh_shell(ssh_host), …)` |
| another OS user's shell | `RemoteShell::over(port, root)`, `execute_tool_on_shell` | `over_shell.execute_over(port, …)` |
| neither | `LocalShell`, `execute_tool_on_shell` | `local.execute(…)`, `extra_env: &[]`, root `Path::new(worktree_root.to_str().unwrap_or(""))`: what `LocalShell::root()` gives today |
| a hosted clone's read | `execute_tool` | `local.execute(…)`, `extra_env: &[]` |

  `root` is `worktree_root.to_string_lossy()`, as today. With no tools installed each of the four answers `refused("this host has no exec tools installed, so {tool_name} cannot run")`.
  A call routed to a jail does not ask for them. The refusals of #1686 for missing ssh shells, and of `UserToolShells`, are decided first, as now.
- `list_exec_tools_from_jail` takes `tools: Option<&SessionTools>` as its fifth parameter. `None` is `FAILED_PRECONDITION`, "this host has no exec tools installed, so it cannot list them". An
  `OfferedToolsUnknown` is `PERMISSION_DENIED` with today's words, "the stack tools are refused: …".

### 4. The session host and the demo VM

`tddy-session-lifecycle`:

- `pub fn with_demo_vm(mut self, service: Arc<dyn tddy_rpc::RpcService>) -> Self`. `HostPorts.demo_vm` becomes `Arc<dyn RpcService>` and `demo_plans` goes. `demo_vm_entry()` keeps its name and its
  coordinate and serves the slot.
- Unwired, the slot is `DemoVmServiceServer::new(NoDemoVm)`, in `svc_demo_vm_ports.rs`: the three methods answer `FAILED_PRECONDITION`, "no demo VM service is installed on this host". So a session room
  still lists the coordinate.
- Gone: the field `demo_vm_state`, its store in `HostStores`, `demo_vm_service_state()`, the two re-exports of `connection_service.rs`.

`tddy-daemon`:

- New `src/runtime/mount_demo_vm.rs`: `pub(super) fn demo_vm_service(host: &DaemonSessionHost) -> Arc<DemoVmServiceImpl>`. It builds `DemoVmState` with an empty table, `host.tddy_data_dir()`,
  `host.user_resolver()`, `host.rpc_activity()`, `host.config().clone()`, and the two ports `mount_host.rs:335` passes now.
- `install_session_host` calls it after `with_idle_tracker` and before `RpcHandlers::install`. `rpc_activity()` is the relay's idle tracker only from that point; built earlier, a demo VM call would no
  longer keep a relay daemon alive.
- `Hosted` gains `demo_vm: Arc<DemoVmServiceImpl>`. `mount_socket.rs` wraps `Arc::clone(&m.hosted.demo_vm)`, so the local socket, HTTP and the session rooms share one table, as today.
- `tasks.rs:145` names `tddy_demo_vm_service::demo_vm_service::DemoVmServiceImpl`.

### 5. Tests

**Where a host needs the tools.** A host whose suite runs a tool outside a jail, or bridges a real jail, gets `.with_session_tools(tddy_tool_engine::session_tools())`:

| Where | Sites |
|---|---|
| `tddy-daemon-rpc/src/test_util.rs`, `TestDaemon::from_host` | 1; it covers every suite that wraps its host there |
| `tddy-daemon-rpc/tests/support/mod.rs`, `tests/rpc_handlers_acceptance.rs` | 2 |
| `tddy-daemon/tests`: `remote_managed_worktree_cross_host`, `session_agent_remote`, `session_room_cross_host`, `relay_forwarding` (`_acceptance`) | 4 files |
| `tddy-room-testkit/tests/session_room_exec_tool_acceptance.rs` | 1 file; its class is `wiring_tests_only`, so its manifest may gain the engine |
| `tddy-session-lifecycle/whole/jail-tests/tests` | 9 files that call `DaemonSessionHost::new` |

A site that was missed fails with "no exec tools installed", or with `NoExecTools` from a jail's bridge. Run the suites; do not trust the list.

**`tddy-session-lifecycle`, its own tests.** They may not name the engine. A new `#[cfg(test)] mod session_tools_double` in `connection_service` has one double, `RecordedTools`, for the three ports:
`local` reads and writes files through the call's `fs` (as `FileTools` in `tddy-daemon-sandbox/src/sandbox_session.rs`); `over_shell` sends `"<root> <tool> <args>"` to the shell and returns its output or its
error; `offered` records the query and returns a fixed list.

| Test | Change |
|---|---|
| `local_exec_tools_user_shell_unit_tests.rs`, 5 that call a tool | the double; the commands they expect are the double's. What the engine sends for `Shell`, `Read` and `Write` is asserted in `tddy-tool-engine/tests/remote_shell_exec_acceptance.rs` |
| of those, `…_lsp_tool_is_refused_over_the_users_shell_rather_than_running_as_daemon` | **renamed** `…_lsp_tool_is_sent_over_the_users_shell_rather_than_running_as_daemon`. The refusal is the engine's, and no test there asserts it: add `read_lints_over_remote_shell_is_refused` to `remote_shell_exec_acceptance.rs` |
| `workspace_sandbox_roster_dispatch_unit_tests.rs`, `…_on_an_unsandboxed_workspace_session_reaches_the_host_worktree` | the double on its host |
| `svc_list_exec_tools_wiring.rs`: `a_project_home_jail_…`, `an_ordinary_jail_…`, `a_stack_node_jail_…` | **moved** (M3), names kept: the role and the sessions base are given to `EngineOfferedTools` |
| the same file, the other three | stay |

New there: a host without tools refuses a local call and runs nothing; a jail's listing asks with the session's role, id and sessions base; without tools it is `FAILED_PRECONDITION`.

**Demo VM.** `starting_a_demo_vm_without_a_demo_plan_reader_is_a_failed_precondition` **moves** (M4), same name and assertions, over a `DemoVmState` the test builds (a config with one `users:` row, no ports).
In its place: `starting_a_demo_vm_on_a_host_without_the_demo_vm_service_is_a_failed_precondition`, through `demo_vm_entry()`. `tddy-daemon/tests/local_token_uds.rs` builds its own `DemoVmState` from its host.

### 6. Manifests and docs

- `tddy-session-lifecycle/BUILD.bazel`: out `tddy-tool-engine`, `tddy-demo-vm-service`, `tddy-vm/api`; in `call-log`. `Cargo.toml`: out `tddy-demo-vm-service`; the line for `tddy-tool-engine` stays and stands for
  the `:api`.
- `tddy-daemon/tests/unbundle_endpoint.rs`: check whether `ENDPOINT` needs the new file below `runtime/`.
- Docs: `module-layout.md` of the lifecycle crate (lines 53, 122, 140), `demo-vm-service.md`, the README of `tddy-tool-engine` (lines 149-153), `daemon-endpoint.md`; the code-issue record of
  `svc_host_builders.rs` if its count moves.
- Afterwards `grep -rnE 'tddy_(tool_engine|demo_vm_service)::' packages/tddy-session-lifecycle/{src,tests}` finds nothing.

### Checks before a push

- `//tools/flat-dependencies:all`; `//packages/tddy-daemon:test-test_placement` and `test-unbundle_endpoint`; `scripts/run-ci-script-checks.sh`; the lost-tests check.
- `bazel test` on `:all` of `tddy-tool-engine`, `tddy-tool-engine/call-log`, `tddy-demo-vm-service`, `tddy-agent-launch`, `tddy-session-lifecycle` with `whole/jail-tests`, `tddy-daemon-rpc` and its three parts, `tddy-daemon`,
  `tddy-room-testkit`, in batches of about 10 targets. The parts of `tddy-daemon-rpc` are included although few of their files change: they run the injected tools.

## Decisions

- **One PR for both rows.** P291 alone is about ten files, and both change `svc_host_groups.rs`, `stores.rs`, `connection_service.rs`, `mount_host.rs` and the same manifests. The streak is near its limit of unmerged PRs.
- **The host is given the demo VM service, not its state.** The alternative, `DemoVmState` and `DemoVmHandle` in a `tddy-demo-vm-service/api`, leaves the host building the service, which needs the implementation. The host
  does nothing with the state but hand it back.
- **The slot is an `RpcService`, not a `dyn DemoVmService`.** The generated server takes a sized type, and the host only mounts it.
- **Three small ports in one value, not one port with three methods.** `ExecTools` is used in four other crates and has four implementations, and a new required method would change them all. One value keeps a host from having
  the tools without their listing.
- **The call log becomes a library, not a fourth port.** It is a codec over the `Fs` it is handed, like `tddy-usage/records`, and two deep modules write it. P151 loses those uses by it.
- **`SessionToolRole` moves without a re-export**, by the rule of the streak. Cost: path edits in eleven files.
- **`with_session_tools` also fills the process-wide slot of `tddy-daemon-sandbox`.** `DaemonSessionHost::new` does that today, and the suites with real jails rely on it. Moved as it is; the daemon fills the slot first, in
  `build_context.rs`. Removing the slot belongs to P290 (n81).
- **A path that is not UTF-8 still fails, with the same error (orchestrator, 2027-01-02).** This row is a refactor. `LocalShell::root()` answers `""` for such a path and the tool runs against that, so the host hands
  `ExecTools` the same value instead of the real path. Pin it with a new unit test in the lifecycle crate (unix): a local call over a worktree path that is not UTF-8 is given the empty root.
- **The renamed test's behaviour moves intact to the engine (orchestrator, 2027-01-02).** `read_lints_over_remote_shell_is_refused` asserts the same refusal, and that nothing runs as the daemon.
- **The engine's own behaviour is not asserted through the lifecycle crate any more.** Its unit tests assert the route; the wiring suites of `tddy-daemon-rpc` run the real tools through a real host.
- **Self-review of the contract:** two rows, two edges. Each name the crate takes from the two implementations, in `src/` and `tests/`, has an end in the tables above. The signatures were written by reading the code and were not
  compiled.

## TODO

- [ ] M1, M2 and § 2.
- [ ] § 3 and § 4.
- [ ] § 5.
- [ ] § 6; guard green with the rows gone; changelog entries.
