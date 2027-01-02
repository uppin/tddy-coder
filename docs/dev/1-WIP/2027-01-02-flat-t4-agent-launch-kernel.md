# flat-t4 n75c: agent launch is given what it takes from the daemon kernel (#flat-t4 75c)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-agent-launch` names the kernel's interface (`tddy-daemon-kernel/api`) and its library parts (`config`, `privilege`) only, its tests included.
- What needs the kernel's implementation is given to it by the session host: the user directories, the activity feed, the per-user daemon sockets and the owner-only bind.
- The wired daemon behaves as before: the same paths, modes, refusals and statuses.

## Rows cut

| Row | From | To |
|---|---|---|
| P13 | `tddy-agent-launch` | `tddy-daemon-kernel` |

P289 (`tddy-session-lifecycle` → `tddy-daemon-kernel`) stays. It is node 80's.

## Every use, on `bb994a304`

55 files under `packages/tddy-agent-launch/src`, unit tests included. Nothing under `tests/` or `whole/` names the kernel.

**Path only.** The item is defined in the interface or a library, and the kernel re-exports it:

| Use | Now from |
|---|---|
| `config::{DaemonConfig, STOP_ANSWER_SLACK, is_wrapper_shim_dir}` | `tddy_daemon_kernel_config` |
| `daemon_identity::*`, `peer_calls::*`, `peer_forwarding::*`, `session_notification::*`, `live_sessions::LiveSessions`, `relay_idle::RpcActivity`, `SessionUserResolver`, `trim_to_option`, `now_unix_ms`, `UserScopedService` | `tddy_daemon_kernel_api::api` |
| `privilege_drop::{resolve_pty_os_user, EffectiveIdentity}`, `user_paths::home_dir_for_user` | `tddy_daemon_kernel_privilege` |

**The seams:**

| Use | Count | § |
|---|---|---|
| `user_paths::OsUserDirs` | 16 | 1 |
| `user_paths::{sessions_base_for_user, projects_path_for_user, repos_base_for_user}` | 21, 5, 1 (lines naming them) | 1 |
| `AgentActivityHub` | 4 | 2 |
| `agent_tool_sockets::AgentToolSockets` | 3 | 3 |
| `owner_socket::{bind_owner_only_on, OwnerSocketKind}` | 1 | 4 |
| `os_user_resolution::resolve_os_user` | 1 | 5 |
| `config::{sandbox_cgroup_config, agent_warmup_options}` | 2, 2 | 6 |
| tests: `next_embedded_socket_path`, `user_socket_path_for_user` | 1, 1 | 7 |

## Boundaries

- No new package, no new part, no external crate new to the workspace, no allowlist row added, no stub, no re-export added in `tddy-agent-launch`.
- Edge lost: P13. Edges gained by `tddy-agent-launch`: `tddy-daemon-kernel/api:api` and `tddy-daemon-kernel/privilege`. `Cargo.toml` keeps `tddy-daemon-kernel`, as the interface has no Cargo package, and gains `tddy-daemon-kernel-privilege`.
- The kernel loses two edges: `tddy-discovery/api` and `tddy-sandbox/api` (§ 6).
- Not touched: the supervisor's handover, the socket paths, `AgentToolSockets`' own behaviour, `tddy-session-split`, `tddy-session-agents`.

## Placement

**Streak:** `#flat-t4`, node 75, slice c, the last one (a: P34 in #1732; b: P31 in #1740)
**Unit:** standalone, one PR
**Base:** `master`, at `bb994a304`
**Branch:** `feature/flat-t4/agent-launch-kernel`

## Dependencies

The contract needs nothing that is not on master. The build comes after #1732 and #1740, because of the files they share:

| PR | Overlap |
|---|---|
| #1740 (n75b) | **Build after it.** 14 of the 55 files: `launch_ports.rs`, `target_ssh_key.rs`, `target_start_agent.rs`, `clone_planner.rs`, `opencode_cli_spawn/{resume, session_start}.rs`, `session_coordinate_handlers.rs`, `session_list_feed_ports.rs`, `host_session_socket.rs`, `conversation_start.rs`, `svc_ensure_project_{available_for_start, home}.rs`, `svc_resume_session.rs`, `workspace_placement.rs`. Also `whole/wiring-tests/{BUILD.bazel, Cargo.toml, README.md}`, both manifests of the crate, and lifecycle's `handler_state.rs` and `user_socket_tests.rs`. It adds a field to `OwnSessionSshKeyDeps`; so does this |
| #1732 (n85a) | **Build after it.** `launch_ports.rs`, `conversation_spawn.rs`, `conversation_spawn_handler.rs`, `conversation_start.rs`, `project_home_launch.rs`, `claude_cli_spawn_steps_tests.rs`, `tddy-agent-launch/BUILD.bazel`; lifecycle's `handler_state.rs`, `svc_host_builders.rs`, `stores.rs` |
| #1738 (n85b) | The same files as #1732, whose commits it carries. Its own work is in `tddy-tool-engine` and `tddy-daemon-rpc`. Any order once #1732 has landed |
| #1733 (n24d) | `handler_state.rs`, `svc_host_builders.rs`, `stores.rs`. Any order |

Seen from the other side: once P13 is cut, a PR that adds a `tddy_daemon_kernel::` path to agent launch does not compile on Bazel. #1732, #1738 and #1740 rebased over this one would have to use the new paths.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P13.json` is deleted.
- [x] `//tools/flat-dependencies:all`: `guard_test` fails on exactly this edge (1 of its 65 tests); the other three targets pass.
- No stubs are pushed.

## Plan

One commit per section, in this order. Path-only edits come first, as they touch the most files and decide nothing.

### 1. The user directories

The port is there, in `tddy-daemon-kernel/api/user_dirs.rs`, and does not change:

```rust
pub trait UserDirs: Send + Sync {
    fn sessions_base_for_user(&self, os_user: &str, config_dir: Option<&Path>) -> Option<PathBuf>;
    fn projects_path_for_user(&self, os_user: &str, config_dir: Option<&Path>) -> Option<PathBuf>;
    fn repos_base_for_user(&self, os_user: &str, repos_base_path: &str) -> Option<PathBuf>;
}
```

`LaunchSessions` gains `pub user_dirs: Arc<dyn UserDirs>`. Every method of it calls `self.user_dirs`. The rest:

| Place | Gets it from |
|---|---|
| `cli_session_worktree.rs:94`, `:241` (`provision_cli_worktree`, `cut_session_home_worktree`) | `CliWorktreeStart.user_dirs: &'a dyn UserDirs`. The function has seven parameters already |
| `opencode_cli_spawn.rs:180` (`start_cli_harness_session`) | `CliSessionStart.user_dirs`, filled at `cli_branch_starts.rs:223` and `:347` |
| `opencode_cli_spawn/resume.rs:521` (`resume_cli_harness_session`) | `ResumedSession.user_dirs`, filled at `:199` |
| `supervised_start_checks.rs:160`, `:331`, and `:241`, which calls the first | `RegisteredProjects<'_>` in place of `projects` and `tddy_data_dir` |
| `target_start_agent.rs:106` (`the_git_url_of_a_target_start`) | the same |
| `target_ssh_key.rs:108` | `OwnSessionSshKeyDeps.user_dirs: Arc<dyn UserDirs>`, filled at `:209` and in `whole/wiring-tests/tests/local_own_session_ssh_key.rs:76` |
| `host_session_socket.rs:325` (`session_probe`) | `HostSocketPorts`, § 4 |

`tddy_session_split::workspace_session::RegisteredProjects { tddy_data_dir, projects, user_dirs }` is there. With it no function gains a parameter: the three that are over clippy's limit today do not grow. Callers: `svc_pr_status_for_caller.rs:405`, `:433` (in a `spawn_blocking` closure, so it clones the `Arc`), and `tddy-session-lifecycle/whole/wiring-tests/tests/supervised_start_checks.rs:174`, `:243`, which may name `OsUserDirs`.

Two unit-test fixtures build a `CliWorktreeStart`: `cli_session_worktree.rs:733` and `workspace_placement.rs:314`. They get a double, `TheDataDirAsGiven`, the one of `tddy-session-split/tests/split_room_hosting_port.rs:470`.

### 2. The activity feed

`AgentActivity` is there, in `tddy-daemon-kernel/api/agent_activity.rs`, and `AgentActivityHub` implements it. `LaunchSessions.agent_activity_hub`, `OwnSessionLister.agent_activity_hub` and the parameter of `read_and_enrich_own_sessions` become `Arc<dyn AgentActivity>`; `ListingHost.agent_activity_hub` becomes `&'a dyn AgentActivity`.

- `ensure_tailing` takes `&dyn AgentActivity` already.
- `jail_launch.rs:285` and `tab_jail_launch.rs:455` pass the feed on as `Arc<dyn AgentActivitySink>`, its supertrait. Rust 1.86 and later coerce that; the toolchain is 1.94.1.

### 3. The per-user daemon sockets

`LaunchSessions.agent_tool_sockets` becomes `Arc<dyn AgentToolSocketBinder>`, as in `SplitSessions`. Its one caller, `cli_agent_steps.rs:256`, awaits `ensure_bound`, which does nothing but call `ensure_bound_blocking`, the port's method. It calls that instead.

`HostSessionSockets::serve_on` also registers a service, so the interface gains one trait in `api/agent_tool_sockets.rs`:

```rust
/// Each OS user's daemon socket, as a service served on it for that user registers itself.
pub trait UserScopedSockets: AgentToolSocketBinder {
    /// Also serve `service`'s per-user entry on every user's socket, beside the roster, from now on.
    fn install_user_scoped_service(&self, service: Arc<dyn UserScopedService>);
}

// tddy-agent-launch
pub fn serve_on(&self, user_sockets: Arc<dyn UserScopedSockets>);
```

`AgentToolSockets` implements it through its method of the same name, which stays. A trait of its own, so that the double in `tddy-session-split`'s tests does not change.

### 4. The owner-only bind

Binding makes directories, binds, and hands a file to another account. That is I/O, so it is no library (guide, § _The classes_): it goes behind a port, in a new `api/owner_socket.rs`:

```rust
/// Which kind of per-OS-user socket is being bound or adopted: how a refusal names it.
pub struct OwnerSocketKind { pub noun: &'static str }   // moves, with HOST_SESSION and USER_DAEMON

/// Binds a socket only one OS user can reach.
pub trait OwnerSocketBinder: Send + Sync {
    /// Bind `path` for `os_user` with no window in which anyone else can reach it.
    fn bind_owner_only(
        &self,
        path: &Path,
        os_user: &str,
        kind: OwnerSocketKind,
    ) -> anyhow::Result<std::os::unix::net::UnixListener>;
}
```

`tddy-daemon-kernel/src/owner_socket.rs` gains `pub struct OwnerSockets { pub fs: Arc<dyn Fs> }`, which calls `bind_owner_only_on`. That function, and the rest of the module, stay for `agent_tool_sockets`.

In agent launch:

```rust
/// What the host-session sockets are bound, checked and probed through.
pub struct HostSocketPorts {
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    pub binder: Arc<dyn OwnerSocketBinder>,
    pub user_dirs: Arc<dyn UserDirs>,
}

pub fn new(framing: Framing, ports: HostSocketPorts) -> Self;
pub fn with_stop_watch_interval(framing: Framing, ports: HostSocketPorts, stop_watch_interval: Duration) -> Self;
```

Callers: lifecycle's `stores.rs:73`, `svc_host_builders.rs:396`, `user_socket_tests.rs:163`, `:222`. One helper in `stores.rs` builds the ports from `fs`.

### 5. Who a token's caller is

`session_coordinate_handlers.rs:316` calls `resolve_os_user(&self.config, &self.user_resolver, token)`. `LaunchSessions::os_user_for_token` (`session_list_feed_ports.rs:327`) has the same body, with the same two refusals. The call becomes `self.os_user_for_token(&req.session_token)?`. The kernel's function stays for lifecycle.

### 6. Two mappings of the configuration

`sandbox_cgroup_config` and `agent_warmup_options` turn a section of `DaemonConfig` into `CgroupConfig` and `WarmupOptions`. Agent launch is their only caller, and names all three types already. They move from `tddy-daemon-kernel/src/config.rs` to a new private module, `tddy-agent-launch/src/config_mappings.rs`:

```rust
pub(crate) fn sandbox_cgroup_config(config: &DaemonConfig) -> tddy_sandbox_api::api::CgroupConfig;
pub(crate) fn agent_warmup_options(config: &DaemonConfig) -> tddy_discovery_api::api::warmup::WarmupOptions;
```

Nothing else in the kernel names `tddy-discovery/api` or `tddy-sandbox/api`, so both leave its `BUILD.bazel`, and their lines its `Cargo.toml`.

Five unit tests move with them, by name: `a_default_configuration_warms_agents_up_on_the_library_defaults`, `a_yaml_warmup_section_overrides_the_defaults`, `a_partial_warmup_section_keeps_the_default_for_what_it_omits`, `a_zero_warmup_budget_is_clamped_to_one_unit`, `maps_daemon_sandbox_cgroup_config_onto_the_plan_field`. Two stay, as they check the environment layer: `an_environment_override_wins_over_the_yaml_it_was_loaded_with` and `an_empty_environment_leaves_the_yaml_values_alone` read `config.agent_warmup.*` instead of the mapped value.

### 7. Tests

| Item | Tests | What happens |
|---|---|---|
| `src/host_session_socket_tests.rs` | 13 | Moves whole to `whole/wiring-tests/tests/host_session_socket.rs`. Every test binds a real socket and reads its owner and mode, so it needs the real binder; a deep module's tests may not name it |
| `src/claude_cli_spawn_steps/claude_cli_spawn_steps_tests.rs:66`, `:111` | | Stays. The two paths are only values here: a file in a temporary directory, and `<data dir>/run/<user>/daemon.sock` written out. The kernel's own tests pin the real ones |
| `src/cli_harness_tmux.rs`, `cli_agent_steps_tests.rs`, `start_request_checks_unit_tests.rs`, `target_messages.rs`, `terminate_capture.rs` | | Path only |

- `host_session_socket_path` becomes `pub` for the moved suite. Everything else it uses is public. `mod host_session_socket_tests` leaves `lib.rs:154`.
- The wiring part gains `tddy-daemon-kernel`, `tddy-stdio-contract`, `libc` and `serde_json`, in both manifests, and a line in its README.
- New: one unit test in agent launch, over a binder double that refuses, that `ensure_bound` passes the refusal on and keeps no server.
- `bazel/acceptance/`: `agent-launch.txt` and `flat-deps-fs-agent-launch.txt` gain the new test target.

### 8. The session host

`handler_state.rs:379`, the one place that builds a `LaunchSessions`, adds `user_dirs: self.user_dirs()`. The two other fields coerce. The host keeps the real types, so `with_agent_tool_sockets`, `agent_tool_sockets()`, `agent_activity_hub()` and their callers in `tddy-daemon` do not change.

### 9. Records

`tddy-agent-launch/docs/module-layout.md` (`:578`, `:595`, `:596`), `tddy-daemon-kernel/docs/daemon-kernel.md` (`:583`, `:690`) and `tddy-daemon-kernel/config/README.md:7`, at the wrap. The size records in `tddy-agent-launch/docs/code-issues/` of the files that grow by a field are measured again.

## Moves

All by hand, unless the one engine lane takes this node:

| What | From | To | Engine-able |
|---|---|---|---|
| `OwnerSocketKind` | `tddy-daemon-kernel/src/owner_socket.rs` | `tddy-daemon-kernel/api/owner_socket.rs` | no: one item, not a module |
| the two mappings, five tests | `tddy-daemon-kernel/src/config.rs` | `tddy-agent-launch/src/config_mappings.rs` | no: items between crates |
| `host_session_socket_tests.rs` | `tddy-agent-launch/src/` | `tddy-agent-launch/whole/wiring-tests/tests/` | no: an in-crate test module, not a test binary |

## Where a seam changes behaviour

None that the daemon shows. No test host is left without an implementation: the session host builds the real ones itself, as it does today.

## What to run

`//packages/tddy-daemon-kernel/...`, `//packages/tddy-agent-launch/...` and `//packages/tddy-session-lifecycle:all`, `//packages/tddy-session-lifecycle/whole/wiring-tests:all`, `//tools/flat-dependencies:all`, the crate's `test-fs_port`, and `tddy-daemon`'s `test_placement` and `unbundle_endpoint`. `run-ci-script-checks.sh` before the push, as manifests change. Test names are compared before and after: 13 and 5 change place, none is lost.

## Decisions

Taken by the planning agent, 2027-01-02.

1. **One PR, not two.** About 55 files in agent launch, and 10 in the kernel and lifecycle. Some 30 of them change a path and nothing else. A first PR with the paths and the user directories would cut no row, and would meet #1732 and #1740 in the same files as the second one. One commit per section keeps it readable. If a section fails in review, the split is: sections 1, 2, 5 and the paths first; 3, 4, 6, 7 and the row second.
2. **On master, not on #1740.** Nothing here needs its contract. The build waits for it all the same.
3. **The bind is a port, not a library part.** A library would leave the 13 tests where they are. But it does I/O, and the guide allows a library none.
4. **No async method on the socket port.** The async one waits for nothing.
5. **The two mappings go to their only caller.** Carrying the mapped values as fields of `LaunchSessions` would work too, and would leave P289 two more uses to cut.
6. **For node 80 (P289):** lifecycle gains `OwnerSockets` and one more `OsUserDirs`, both in `stores.rs`. They move to the composition root with the others there.
7. **Self-review of the contract against this changeset:** the one deleted row is the one the plan cuts.

## Green wave

After #1732 and #1740. Then P289 (n80) can be planned on it.
