# flat-t4 n45b: the session host is given what serves its terminals (#flat-t4 45b)

**Type**: Refactor
**Complexity**: 4/5 (little production code; 36 suites move)
**Snapshot mode:** full

## Responsibility

- `DaemonSessionHost` says who may reach its terminals, which ones run and who drives them. The daemon builds
  `terminal_session.TerminalSessionService` over those answers.
- A session room serves the terminals through a port the daemon installs. A host without it refuses a room, by name.
- `tddy-session-lifecycle` stops naming `tddy-terminal-rpc`, its tests included. It keeps the `api/`.
- The daemon behaves as before: the same RPC answers, refusal texts and log lines. No message and no file on disk changes.

## Rows cut

| Row | From | To |
|---|---|---|
| P312 | `tddy-session-lifecycle` | `tddy-terminal-rpc` |

It closes `docs/dev/todo/2026-12-30-flat-t4-terminal-service-assembly.md`. That file counted 45 suites; 36 are left on
`4c1e62e1b`, the others are in wiring parts already.

## Every use, on `4c1e62e1b`

Production, under `packages/tddy-session-lifecycle/src`:

| Place | Use | After |
|---|---|---|
| `lib.rs:67` | re-exports `pty_runtime`, `tddy_user_config` | gone: nobody names either through this crate |
| `terminal_session_adapter.rs`, `svc_host_groups.rs:233`, `svc_activity_ports/orchestrator_presence.rs:13-14`, `session_dir_recorded_history.rs:11` | `api::{MAIN_TERMINAL_ID, TerminalSession, TerminalSessionStore, LoginShells}` | path: `tddy_terminal_rpc_api::api` |
| `session_dir_recorded_history.rs:12` | `RecordedTerminalHistory` | the api, § 2 |
| `connection_service/svc_terminal_ports.rs:16`, `:450-459` and its `target_tabs`, `target_agent_tabs`, `target_tmux_tabs`, `jailed_tabs`, `recorded_tabs`, `tmux_host` | `ControlChange`, `ControlClaim`, `MainReattach`, `TerminalDescriptor`, `TerminalKind`, `TerminalLaunch`, `TerminalRoster`, `TerminalSessionPorts`, `TmuxHost`, `TmuxListing`, `TmuxSession` | the api, § 2 |
| `svc_terminal_ports.rs:174` | `bridge::DEFAULT_INITIAL_FRAME_BYTES` | the api, § 2 |
| `svc_terminal_ports.rs:512`, `recorded_tabs.rs:25` | the generated `LaunchNode` | the contract part, § 1 |
| `svc_terminal_ports.rs:138`, `:148` | **`build_terminal_session_entry`, `TerminalSessionServiceImpl::new`** | § 3 |

Only the last line uses the implementation. Who calls the two methods there, apart from tests:
`svc_session_files_ports.rs:85` (the session room), `tddy-daemon/src/runtime/mount_entries.rs:17`, `mount_socket.rs:73`.

Tests, under `packages/tddy-session-lifecycle/tests`: 36 of 88 suites reach the service, directly or through ten fixture files. § 4.

## Boundaries

- New part `packages/tddy-terminal-rpc/proto`, crate `tddy-terminal-rpc-proto`, class `contract`. Depends on `tddy-rpc` only.
- New parts `packages/tddy-session-lifecycle/whole/terminal-tests` and `whole/cli-agent-tests`, class `wiring_tests_only`.
- Edges gained: `tddy-terminal-rpc` and its `api/` → `tddy-terminal-rpc/proto`; `tddy-session-lifecycle` → that part and
  `tddy-terminal-rpc/api`; every package that names the generated messages → that part (§ 1).
- No external crate new to the workspace, no allowlist row, no stub.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, and the ssh and Coder code in `tddy-agent-launch`.

Size (`lines.py`, production / tests):

| Package | Before | After, about | |
|---|---|---|---|
| `tddy-session-lifecycle` | 21,437 / 34,219 | 21,430 / 23,150 | over already; the suites leave, the shared fixtures stay |
| `whole/terminal-tests` | - | 0 / 5,300 | new, 23 suites |
| `whole/cli-agent-tests` | - | 0 / 5,800 | new, 13 suites |

One part would hold 11,100 lines, over the limit. `tddy-terminal-rpc` only loses code.

## Placement

**Streak:** `#flat-t4`, node 45b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/terminal-service-assembly`

## Dependencies

**None. It can be built at once.** #1686, which rewrote most of these files, is in the base.

| PR | Overlap |
|---|---|
| #1726 (n54d) | Any order. It names `tddy_terminal_rpc::{TerminalRoster, TerminalKind, TerminalLaunch, TerminalDescriptor, TerminalSessionPorts, NoTmux, …}` from a wiring crate, and those paths stay. The generated messages change path in `tddy-coder/.../connection_service_participant/tests.rs:130` and `tddy-coder-cli/tests/session_participant_engines_acceptance.rs:16`; it moves the tests of the first into the second |
| #1724 (n79) | `svc_host_groups.rs`, `lib.rs`, `mount_socket.rs`, `tasks.rs`, `BUILD.bazel` and `Cargo.toml` of the lifecycle crate, the nine suites of `whole/jail-tests`, and the suites of `tddy-daemon` and `tddy-room-testkit` that open a room. Other lines. Any order |
| #1687 (n46b) | `svc_host_builders.rs`, the same manifests, and suites that run a terminal. It fills `a_host_assembly()`, so few call sites. **Better after this one:** then it finds the suites in wiring parts |
| #1720 (n24c) | `lib.rs` and the manifests of the lifecycle crate. Any order |
| #1717, #1718 | `tddy-daemon/src/runtime/tasks.rs`, one line each; root `BUILD.bazel`. Any order |
| #1715, #1719 | `Cargo.lock`; #1719 also `mount_host.rs`, which this does not edit |

## Green wave

One builder. § 1, § 2, § 3, then the suites part by part: the tree builds after each.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P312.json` is deleted.
- [x] `//tools/flat-dependencies:all` with the file deleted: `guard_test` fails on exactly this edge (1 of its 65 tests);
  the other three targets pass.
- No stubs are pushed.

## Plan

### Moves

Each works with the restructure engine or by hand. By hand: recorded under _Decisions_ as "hand move (operator, 2027-01-02)".

| # | What | From | To |
|---|---|---|---|
| M1 | `build.rs`, whole; the module `proto` of `src/lib.rs`; `TERMINAL_SESSION_DESCRIPTOR_BYTES` | `packages/tddy-terminal-rpc` | `packages/tddy-terminal-rpc/proto/build.rs`, `proto/src/lib.rs` |
| M2 | enum `TerminalKind`, without its methods; structs `TerminalLaunch`, `TerminalDescriptor`, `TmuxListing` | `tddy-terminal-rpc/src/service/ports/terminal_kind.rs`, `ports.rs` | `tddy-terminal-rpc/api/launch.rs`; `TmuxListing` to `api/tmux.rs` |
| M3 | traits `TmuxHost`, `TerminalRoster`, `MainReattach`; aliases `GithubUserResolver`, `OsUserResolver`; struct `TerminalSessionPorts` | `tddy-terminal-rpc/src/service/ports.rs` | `tddy-terminal-rpc/api/service_ports.rs` |
| M4 | trait `RecordedTerminalHistory` | `tddy-terminal-rpc/src/service/recorded_history.rs` | `tddy-terminal-rpc/api/service_ports.rs` |
| M5 | constant `DEFAULT_INITIAL_FRAME_BYTES`, with its docs | `tddy-terminal-rpc/src/bridge.rs:34` | `tddy-terminal-rpc/api/service_ports.rs` |
| M6 | the 23 suites of § 4, whole | `tddy-session-lifecycle/tests` | `tddy-session-lifecycle/whole/terminal-tests/tests` |
| M7 | the 13 suites of § 4, whole | `tddy-session-lifecycle/tests` | `tddy-session-lifecycle/whole/cli-agent-tests/tests` |

Engine line for each suite of M6 and M7, not checked with the engine; M1 to M5 move items out of files that stay:

```json
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-session-lifecycle/tests/<suite>.rs","path":"<suite>"},"to":"packages/tddy-session-lifecycle/whole/<part>"}
```

### 1. The contract part for `terminal_session.proto`

The part is the directory the `.proto` is in today, so `terminal_session.proto` does not move and
`scripts/generated-code.manifest` does not change. It gets `BUILD.bazel` (`build_script = True`, `protoc = True`,
`build_deps = ["//packages/tddy-codegen"]`, `deps = ["//packages/tddy-rpc"]`), `Cargo.toml`, `README.md`, `build.rs` and
`src/lib.rs`, in the form of `packages/tddy-build/proto`.

- `src/lib.rs` keeps `pub mod proto { pub mod terminal_session; pub mod tonic_terminal_session }`, so the two `crate::proto::…` paths
  that `build.rs` hands the generators stay true. In `build.rs` only the two arguments of each `compile_protos` change, to
  `"terminal_session.proto"` and `"."`.
- `exports_files` moves with it. The label becomes `//packages/tddy-terminal-rpc/proto:terminal_session.proto`:
  `tddy-service/BUILD.bazel:24`, and `per_test_data` of `tests/terminal_session_service_acceptance.rs`, which reads the file by
  its path and no longer finds it among its package's own files.
- `tddy-terminal-rpc` loses its build script, `protoc` and `build_deps`.

Path `tddy_terminal_rpc::proto` → `tddy_terminal_rpc_proto::proto`, with no re-export left:

| Package | Files |
|---|---|
| `tddy-terminal-rpc` | 9 in `src` (`crate::proto`), 14 that name the crate, most in `tests` |
| `tddy-session-lifecycle`, all parts | 33 |
| `tddy-daemon` | `local_socket_server.rs`, `runtime/mount_socket.rs`, `tests/local_token_uds.rs`; the descriptor in `runtime/build_context.rs:229` |
| `tddy-coder` 1, `tddy-coder-cli` 2, `tddy-livekit-compat-tests` 1, `tddy-sandbox-app` 1 | tests, but for `daemon_client.rs` |

### 2. The port traits

They keep their signatures, but for the path of `LaunchNode` in `TerminalRoster::launch_chains`. New beside them, in
`api/service_ports.rs`:

```rust
/// Serves `terminal_session.TerminalSessionService` over what one host answers.
pub trait TerminalServing: Send + Sync {
    /// The entry a host registers.
    fn entry(&self, ports: TerminalSessionPorts) -> tddy_rpc::ServiceEntry;
}
```

`tddy-terminal-rpc`:

- `pub struct ServedTerminals;` in `src/service/entry.rs` implements it with `build_terminal_session_entry`.
- `lib.rs` and `service.rs` re-export the interface's names, as the policy has it for every `api/`: no path of a wiring caller changes.
- `TerminalKind::from_request` and `from_wrapped_request` decide what may wrap what, so they stay, as functions, in
  `src/service/requested_kind.rs`:

```rust
pub fn requested_kind(kind: &str, tmux_session: &str) -> Result<TerminalKind, Status>
pub fn requested_wrapped_kind(kind: &str, tmux_session: &str, wrappers: &[LaunchNode]) -> Result<TerminalKind, Status>
```

  The bodies and their five private helpers move word for word. Callers: `service.rs:311` and the eight `tests/terminal_kind_*.rs`.
- `NoTmux`, `NoMainReattach`, `NoRecordedHistory`, `OsLoginShells`, `login_shell_for` and the coordinate stay in the implementation.

### 3. The session host and the daemon

`tddy-session-lifecycle`:

- `terminal_session_ports(&self) -> TerminalSessionPorts` becomes `pub`, body unchanged. `terminal_session_entry()` and
  `terminal_session_service()` go.
- `HostInstalls` gains `terminal_serving: Option<Arc<dyn TerminalServing>>`. Beside `with_login_shells`:
  `pub fn with_terminal_serving(mut self, serving: Arc<dyn TerminalServing>) -> Self`, with
  `debug_assert_rpc_families_not_installed` as its neighbours have.
- `session_room_roster` asks for the families first, then for the terminals, so a host with neither is refused in today's words.
  The order of the entries does not change. Without the port: `FAILED_PRECONDITION`, "this host has no terminal service
  installed (`with_terminal_serving`), so a session room cannot serve its terminals".

`tddy-daemon`:

- `runtime/mount.rs:191`, after `with_login_shells`: `.with_terminal_serving(Arc::new(tddy_terminal_rpc::ServedTerminals))`. It
  is before `install_session_host`, which takes the host's last snapshot.
- `mount_entries.rs:17`: `tddy_terminal_rpc::build_terminal_session_entry(connection_arc.terminal_session_ports())`.
- `mount_socket.rs:73`: `TerminalSessionServiceImpl::new(connection_arc.terminal_session_ports())`. `tasks.rs:149` stays.

**Where behaviour could change.** One place: a host that opens a session room without the port. The daemon always installs it. Of
the tests, only those that open a room need it:

| Where | Hosts |
|---|---|
| `tddy-session-lifecycle/whole`: `wiring-tests/tests/session_room_acceptance.rs:602`, `tools-cli-tests/tests/session_sync_livekit_acceptance.rs:299` | 2 |
| `tddy-daemon/tests`: `remote_managed_worktree_cross_host`, `session_agent_remote`, `session_attach_cross_host`, `session_room_cross_host`, `split_session_resume`, `relay_forwarding`, `staging_forwarding` (`_acceptance`) | those that open one |
| `tddy-room-testkit/tests/session_room_exec_tool_acceptance.rs` | 1; its class is `wiring_tests_only`, so its manifest may gain `tddy-terminal-rpc` |

A site that was missed fails with the words above. Most of these suites need a LiveKit server, which CI skips: run them
with `scripts/bazel-livekit.sh`.

### 4. The suites

**`whole/terminal-tests`** (23 suites, 147 tests): `agent_terminal_history_recording_acceptance`, `agent_terminal_tabs_acceptance`,
`deleted_jail_recording`, `dormant_session_tabs_acceptance`, `primary_checkout_claim_acceptance` (T), `resume_tab_roster_acceptance` (T),
`sandbox_agent_tab_acceptance`, `sandbox_shell_tab_acceptance`, `sandbox_shutdown_acceptance`, `sandbox_terminal_parity_acceptance`,
`session_liveness_acceptance`, `shutdown_terminations` (T), `tab_roster_acceptance` (T), `target_agent_tab_acceptance`,
`target_shell_tab_acceptance`, `terminal_control_acceptance`, `terminal_input_ack_acceptance`, `terminal_input_while_holding_control`,
`terminal_mode_replay_acceptance`, `terminal_session_acceptance`, `tmux_new_session_acceptance` (T), `tmux_tabs_acceptance` (T),
`tmux_wrapped_tab_acceptance` (T).

**`whole/cli-agent-tests`** (13 suites, 140 tests): `agent_tool_socket_per_user_acceptance`, `claude_cli_fullscreen_renderer`,
`claude_cli_tmux_reattach_acceptance` (T), `cli_harness_tmux_acceptance` (T), `cursor_cli_from_spec_acceptance`,
`cursor_cli_resume_chat_acceptance`, `cursor_cli_session_acceptance`, `harness_clis_from_spec_acceptance`, `opencode_cli_session`,
`usage_context_acceptance`, `warp_cli_session`, `workspace_session_placement_acceptance`, `yaml_only_agent_acceptance` (T).

The ten marked (T) need `tmux`: they are all of the crate's `nonhermetic_tests`, and that list moves with them.

- The bodies and names stay. `host.terminal_session_service()` becomes `TerminalSessionServiceImpl::new(host.terminal_session_ports())`,
  in the moved suites, in the fixtures and in `whole/jail-tests`.
- **The fixtures do not move.** `tests/support` and the other directories stay where the four existing parts take them from, with
  `#[path = "../../../tests/support/mod.rs"] mod support;`. No suite that stays in the crate uses a fixture file that names the
  terminal service; this was checked file by file.
- Both manifests follow `whole/worktree-tests`: `test_compile_data`, `test_bins`, `stage_test_bins`, `TDDY_TOOLCHAIN_DIR` with the part's
  own path. **Without the feature `real-git`**, so the hosts keep the stub git they run today (`tests/host_git/fixture.rs`).
- The parts that compile the fixtures (`jail-tests`, `tools-cli-tests`, `wiring-tests`, `worktree-tests`) gain the proto part.
- `tests/no_agent_name_gates.rs:401`, `the_fixture_sources`: add the two new directories, or the scan loses 36 files without a word. They
  join its data as the directory of `whole/wiring-tests` does.
- New, in `tests/rpc_families_port_acceptance.rs`, through `ReachableSessions::session_services`, with families that serve nothing:
  `a_host_without_a_terminal_service_refuses_a_session_room_naming_what_is_missing`, and
  `a_session_room_serves_the_terminals_of_the_service_the_host_was_given`, over a double of `TerminalServing`.

### 5. Manifests and docs

- `tddy-session-lifecycle/BUILD.bazel`: `//packages/tddy-terminal-rpc` becomes `/api:api`, and the proto part joins. `Cargo.toml` keeps
  `tddy-terminal-rpc`, which stands for the `:api`, with the comment the other such lines have. Dev deps the suites leave unused go.
- Three new packages: the root `BUILD.bazel` lists, the workspace members, `crates.json`, `Cargo.lock`.
- Comments that give a moved suite's path: `tddy-coder-cli/tests/two_server_parity_acceptance.rs`,
  `tddy-coding-agent-specs/tests/{cursor_spec,harness_specs}_acceptance.rs`, `tddy-agent-launch/BUILD.bazel`.
- At the wrap: `terminal-session-service.md`, the README of `tddy-terminal-rpc`, `module-layout.md` of the lifecycle crate; the todo file goes.
- Afterwards `grep -rnE 'tddy_terminal_rpc::' packages/tddy-session-lifecycle/src` and the same over the suites left in `tests/*.rs` find nothing.

### Checks before a push

- `//tools/flat-dependencies:all`; `tddy-daemon:test-test_placement` and `test-unbundle_endpoint`; `test-fs_port` of `tddy-terminal-rpc`
  and of the lifecycle crate; `scripts/run-ci-script-checks.sh`.
- `bazel test` on `:all` of `tddy-terminal-rpc` with `api` and `proto`, `tddy-session-lifecycle` and its six parts, `tddy-daemon`,
  `tddy-room-testkit`, `tddy-coder-cli`, `tddy-sandbox-app`, `tddy-service`, in batches of about 10. The ten (T) suites with
  `--config=host-tools`.
- The lost-tests check: the names of the 287 moved tests before and after, and each in the output of a run.

Files: about 120, of which 36 are renames and about 55 change only a path.

## Decisions

- **The suites move; they are not rewritten on a double.** What they check is the real service over the real host: offsets, replay, control,
  tabs. A double would leave nothing to check.
- **A port for the service, not the finished entry.** The room builds its entry from the same host the request reached, as today. An entry
  handed in before the host exists would need the host.
- **The port is a builder, not a field of `HostAssembly`.** `HostAssembly` is in a contract part, which may not name an `api/`. Cost: a host
  can be built without it, so the refusal above exists.
- **The generated code is a contract part, not in `api/`.** An `api/` cannot have a build script. Cost: every user of the `api/` now compiles
  the generated messages too.
- **No re-export of `proto`**, by the rule of the streak. Cost: path edits in about 50 files.
- **The unused modules `pty_runtime` and `tddy_user_config` of `tddy-terminal-rpc` stay.** This PR takes their last re-export away. Removing
  them deletes files and moves two tests to `tddy-daemon-kernel/privilege`; that is a separate clean-up.
- **The two new parts are split by subject**, terminals and tabs against agents' CLIs, so neither starts near 10,000 lines.
- **Self-review of the contract:** one row, one edge. Each name the crate takes from `tddy-terminal-rpc` has an end above. The
  signatures were written by reading the code and were not compiled.

## TODO

- [ ] § 1 and § 2.
- [ ] § 3.
- [ ] § 4.
- [ ] § 5; guard green with the row gone; changelog entries.
