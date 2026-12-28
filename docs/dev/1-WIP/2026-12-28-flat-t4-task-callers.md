# Flat dependencies, tranche 4: the task registry's callers (#flat-t4 3)

**Type**: Refactor
**Complexity**: 2/5

## Responsibility
Six crates stop depending on the deep `tddy-task` and hold the `Tasks` port instead. No behaviour moves:
the registry stays in `tddy-task`, and the daemon and runner wiring build it and pass it in.

## Rows cut
P463 `tddy-daemon-rpc`, P474 `tddy-host-roster`, P479 `tddy-index-daemon`, P488 `tddy-model-registry`,
P509 `tddy-sandbox-runner`, P536 `tddy-session-split`, all `-> tddy-task`.

## Boundaries
Out of scope: `LoggedProcess` in host-service (P476), recording (P468, P532), agent-launch's forget (P424),
`tddy-tool-engine`'s own row (P561) and `tddy-vm`'s (P568). Those edges stay.

## Dependencies
None.

## Where each name comes from
| Name | Real path | Bazel dep |
|---|---|---|
| `Tasks`, `TasksFactory`, `TaskBody`, `TaskFilter`, `TaskState`, `TaskRegistryEvent`, `TaskHandle`, `TaskId`, `TaskSpec`, `TaskStatus`, `TaskContext`, `TaskLabels`, `Retention`, `TaskChannel`, `ChannelKind`, `LABEL_HOST` | `tddy_task_api::api` (`tddy-task/api/mod.rs:14-22`) | `//packages/tddy-task/api` |
| `LogLine`, `LogStream`, `GrepQuery` | `tddy_task_handle::task_log` (`handle/src/lib.rs:15`) | `//packages/tddy-task/handle:tddy-task-handle` |
| `TerminalCapture`, `TextGrid` | `tddy_task_handle::terminal_capture` (`handle/src/lib.rs:16`) | same |
| `MemTasks` (tests) | `tddy_task_contract::MemTasks` (`contract/src/lib.rs:14`) | `//packages/tddy-task/contract:tddy-task-contract` |
| `CancellationToken` | `tokio_util::sync::CancellationToken` | `tokio-util` |

`TerminalCapture`, `TextGrid` and the log types are NOT re-exported by the api.

## Plan
Line numbers are at master `3a74e1348`. "registry" means the concrete `TaskRegistry`.

### 1. tool-engine takes the port (needed by P488 and P509)
`registry: &TaskRegistry` becomes `registry: &dyn Tasks` at `tddy-tool-engine/src/lib.rs:194` (`execute_tool`),
`:217` (`execute_tool_with_env`), `shell_tool.rs:49` (`register_sync_task`), `:75` (`tool_shell`), `:148`
(`tool_await`), `shell/remote_tools.rs:18,235`. `shell_tool.rs:101` `registry.spawn(body, kind, session_id, vec![ch])`
becomes `registry.spawn_with(Box::new(body), TaskSpec { kind, session_id, channels: vec![ch], ..Default::default() })`
(same default labels and retention, no log). Callers passing `&TaskRegistry` coerce and do not change.

### 2. host-service's `HostLifecycle` takes the port (needed by P463)
`host_tools.rs:299,309` pass the daemon's registry into it, so P463 cannot be cut without this.
`tasks: &TaskRegistry` becomes `tasks: &dyn Tasks` in the trait (`tddy-host-service/src/host_lifecycle.rs:149-159`)
and its impls: `host_lifecycle.rs:313,325`; `coder_lifecycle.rs:90` (`run_op`), `:216`, `:234`;
`tddy-vm/src/host_lifecycle.rs:216,247`; fakes `tddy-daemon-rpc/tests/host_tools_acceptance.rs:215,241,276,280`,
`tddy-host-roster/tests/support/mod.rs:217,225`. `spawn_with` calls box their body
(`coder_lifecycle.rs:130`, `tddy-vm/src/host_lifecycle.rs:233,260`). host-service and vm add the `:api` dep.

### 3. P463 daemon-rpc
- `exec_tool/task_tools.rs:104,112`: `registry: TaskRegistry` -> `Arc<dyn Tasks>` (uses only `get_by_str`, `list_matching`, `cancel_task`).
- `exec_tool/host_tools.rs:37,44,68,76`: `tasks: TaskRegistry` -> `Arc<dyn Tasks>`; `:299,309` pass `self.tasks.as_ref()`.
- `project_home/terminal.rs:3`: `tddy_task::TextGrid` -> handle. `task_tools.rs:16`: api and handle.
- Callers: `tddy-daemon/src/runtime/mount.rs:223` (`hosted.task_registry.clone()`) and `:237` wrap in `Arc::new`.
- Tests (`task_tools_acceptance`, `host_tools_acceptance`, `terminate_session_acceptance`,
  `project_home_terminal_keys_acceptance`, `support/mod.rs:43`): `MemTasks` and the api/handle paths.

### 4. P474 host-roster
- `roster.rs:37` `pub tasks: TaskRegistry` -> `Arc<dyn Tasks>`; `activity.rs:41,51` likewise (uses `list_matching`, `subscribe_list`).
- Callers: `tddy-daemon/src/host_roster_wiring.rs:310` (`HostRosterDeps { tasks }`) and `:339` (`HostActivityPublisher::new`);
  `tddy-session-lifecycle/tests/host_launch_one_call_start_acceptance.rs:154`;
  `tddy-daemon-rpc/tests/host_tools_acceptance.rs:358`; `whole/wiring-tests/.../host_activity_publisher_acceptance.rs:59`.
- Tests `support/mod.rs`, `roster_live_view_acceptance`: `MemTasks`.

### 5. P488 model-registry
- `lib.rs:80` `build_model_acp_entry(.., tasks: TaskRegistry, ..)`, `acp_service.rs:55,64,132`,
  `tool_dispatcher.rs:22,35`: `Arc<dyn Tasks>`; `tool_dispatcher.rs:82` passes `self.tasks.as_ref()`.
- Caller: `tddy-daemon/src/runtime/mount_entries.rs:174` wraps in `Arc::new`.
- `lib.rs:139` is inside `#[cfg(test)]`, so no factory: it and `tests/model_acp_service_acceptance.rs:215,838` use `MemTasks`.

### 6. P509 sandbox-runner
- `runner.rs:1970` `run_workspace_tool_runner(args, worktree, fs)` gains `tasks: Arc<dyn TasksFactory>`, handed to
  `run_workspace_tool_runner_inner` (`:1765`); `:1802` becomes `tasks.new_tasks()`; field `:1830` `Arc<dyn Tasks>`.
- Only caller: `tddy-sandbox-runner/whole/src/main.rs:44`, passes `Arc::new(tddy_task::TaskRegistryFactory)`; whole adds the dep.

### 7. P536 session-split
- `service_util.rs:45` `task_registry: &tddy_task::TaskRegistry` -> `&dyn Tasks`; `run_semantic_index_blocking` already takes `&dyn Tasks`.
  Its callers (`tddy-agent-launch` `cli_session_worktree.rs:621`, `svc_index_workspace_worktree.rs:34`) coerce and do not change.
- `split_claude_cli_start.rs:3`, `tests/split_room_hosting_port.rs:50`: `tokio_util`; `svc_spawn_split_agent/startup.rs:9`: api.

### 8. P479 index-daemon
- `src/` only names the registry in a doc comment (`lib.rs:4`). The 15 test files' `TaskRegistry::new()`
  (arguments to `LspRegistry::new(.., Arc<dyn Tasks>, ..)`) become `MemTasks::new()`; dev dep on the contract.
  `tddy-task` goes from the package altogether (a test-only edge would be a `T` row). `whole/` keeps its own.

### Manifests
Each `from` BUILD.bazel drops `//packages/tddy-task` and adds the deps above. Cargo.toml follows the existing
`tddy-lsp` convention: the api has no Cargo manifest, so a crate that imports `tddy_task_api` keeps the `tddy-task`
entry under Cargo, adds `tddy-task-handle`/`-contract`/`tokio-util` where named, and drops `tddy-task` only where nothing
imports it (index-daemon). Cargo.lock lists are hand-edited.

## Verification
`scripts/bazel-run.sh` build with `-Dwarnings` of every changed package and the rdeps of changed surfaces;
`//tools/flat-dependencies:all`; the hermetic structure tests; `scripts/run-ci-script-checks.sh`; rustfmt.

## Decisions
Signatures checked by the orchestrator against master before [G]; all match.
- `tddy-tool-engine` and host-service `HostLifecycle` take `&dyn Tasks`: without it P488, P509 and P463 cannot be cut.
  Alternative: keep those rows for wave 2.
- P488 takes `Arc<dyn Tasks>` (its `TaskRegistry::new()` was test code); P509 takes a `TasksFactory` from `whole/`.
- P536: callers coerce, so session-lifecycle does not change.
- P479 tests move to `MemTasks`; a test-only edge would be a `T` row.
- Cargo follows the `tddy-lsp` convention (the api has no Cargo manifest).
- P561 is left out of this node.
- Rebased onto 970f2dcef: #1487 had already moved `tddy-tool-engine`, `HostLifecycle` and `tddy-vm` to `&dyn Tasks`; its
  version is kept, and this node adds only the callers, the test fakes and the six crates' changes. CI slots were
  idle, so the branch was pushed while the local `-Dwarnings` batches were still running.
