# flat-t4 n39b: the session host is given its git, its framing and its ssh shells (#flat-t4 39b)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `DaemonSessionHost::new` takes one value, `HostAssembly`, in place of its last argument `sandbox_ports`. It holds the sandbox ports, the
  git resolver and the stdio framing. The host stops choosing the last two.
- The OpenSSH shells an exec tool reaches a target through are installed with a builder. A host with none refuses that call by name.
- `tddy-session-lifecycle` stops naming `tddy-git-exec`, `tddy-stdio` and `tddy-remote-shell`, its tests included.
- No function, type, module or test file changes place. The daemon behaves as before, and no RPC changes.

## Rows cut

| Row | From | To |
|---|---|---|
| P528 | `tddy-session-lifecycle` | `tddy-git-exec` |
| P531 | `tddy-session-lifecycle` | `tddy-stdio` |
| P299 | `tddy-session-lifecycle` | `tddy-remote-shell` |

## How large it is

By grep on `0dc78ec4e`. "Sites" are the expressions that hand sandbox ports to a host, as an argument of `DaemonSessionHost::new`
(147 with the fixture, in 137 files) or of a `test_util` function that calls it:

| Where | Sites | Files |
|---|---|---|
| `tddy-session-lifecycle/src` (unit tests) | 14 | 14 |
| `tddy-session-lifecycle/tests` | 88 | 67 |
| `tddy-session-lifecycle/whole/` (4 parts) | 31 | 29 |
| `tddy-daemon-rpc/src` (unit tests), `/tests` | 52 | 38 |
| `tddy-daemon-rpc/whole/` (2 parts) | 51 | 44 |
| `tddy-daemon/tests` | 17 | 9 |
| `tddy-telegram-control/whole/wiring-tests`, `tddy-room-testkit/tests`, `tddy-desktop/src-tauri/tests` | 5 | 5 |
| **Total** | **258** | **206** |

Each is the same edit: `tddy_sandbox_testing::a_sandbox_ports()` becomes `tddy_session_lifecycle_testing::a_host_assembly()`. Five more sites
pass the real `SandboxEffects` (step 5). The compiler names every one of them. About 20 production files change by hand.

Not every `a_sandbox_ports()` goes: calls that build a jail or a context directory (`JailedWorkspaceSandboxProvisioner::new`,
`HostContextDirs`, `TabJailAgentPlanner`, all of `tddy-daemon-sandbox`) keep it. A blind replacement over a file is wrong.

## Boundaries

- Two new parts of `tddy-session-lifecycle`:
  - `contract/`, crate `tddy-session-lifecycle-contract`, class `contract`: `HostAssembly`, nothing else. Depends on `tddy-sandbox/contract`,
    `tddy-git-exec/contract`, `tddy-stdio/contract`.
  - `testing/`, crate `tddy-session-lifecycle-testing`, class `library_for_tests`, `testonly`: `a_host_assembly()`. Depends on the contract,
    `tddy-sandbox/testing`, `tddy-workspace-bins`, `tddy-stdio-testing`.
- Edges gained, all to contracts, interfaces or libraries for tests:
  - `tddy-session-lifecycle`: `contract`, `tddy-stdio/contract`, `tddy-remote-shell/api`; its tests: `testing`, `tddy-stdio-testing`.
  - `tddy-daemon-rpc` (its `test_util`) and `tddy-daemon`: `contract`. The packages of the table above: `testing`, for tests.
- No external crate new to the workspace, no allowlist row, no stub.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`. `Cargo.toml` of `tddy-session-lifecycle` already names
  `tddy-remote-shell`, and that line stays: it stands for the `:api`, as in `tddy-worktree-service`. No manifest gains the name.
- Size: `tddy-session-lifecycle` is over the line limit already (20,617 / 36,736). This adds about 60 lines to it.

## Placement

**Streak:** `#flat-t4`, node 39b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/lifecycle-assembly`
**Why standalone:** every port is on `master`. Its order after #1685 is a matter of shared files, not of an API.

## Dependencies

Implementation starts after #1685 (n83a) has landed.

| PR | Shared files |
|---|---|
| #1685 (n83a) | 20 of the 206 files, all in `tddy-daemon-rpc` (17 of them under `tests/`); `handler_state.rs`; manifests of `tddy-daemon-rpc`. It adds `user_dirs()` beside `git()` and replaces three `OsUserDirs` there; this changes the body of `git()` and the `git:` fields |
| #1664 (n64b) | 34 of the 40 files that call `with_artifact_manifests`, which stands two lines below the argument changed here; 10 of the suites it moves; `handler_state.rs`, `svc_session_files_ports.rs`, `mount_host.rs`, `test_util.rs`, `test_util/signing.rs` |
| #1670 (n67) | `handler_state.rs`, `svc_host_builders.rs`, `svc_host_groups.rs`, `coding_agent_launcher.rs` with `headless.rs` and `headless_tests.rs`, `mount_host.rs`, `tddy-daemon-rpc/src/test_util.rs`; the suites it moves to `whole/coding-agent-tests`, a part that then needs `testing` |

**Order: #1685, then #1664 and #1670 as they come, then this.** The call-site edit is mechanical and can be made again in minutes on
whatever is on `master`; the moves of the other two cannot. If this lands first, each of them takes `a_host_assembly()` in its moved suites.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P528.json`, `P531.json` and `P299.json` are deleted.
- [x] `//tools/flat-dependencies:all` on commit 2: `guard_test` fails on exactly the three edges (1 of its 65 tests); the other three
      targets pass.
- No stubs are pushed.

## Green wave

After #1685. One lane. Steps 1 to 4 compile the crate; step 5 is the long one and can be given to a compile-only implementer.

## Plan

### 1. The value

`packages/tddy-session-lifecycle/contract/src/lib.rs`:

```rust
/// What a session host is assembled over: the effects the program that builds it chooses once.
#[derive(Clone)]
pub struct HostAssembly {
    /// The sandbox's host effects, for every jail the host spawns.
    pub sandbox: tddy_sandbox_contract::ports::SandboxPorts,
    /// The git the host runs, resolved each time one is needed.
    pub git: tddy_git_exec_contract::GitResolver,
    /// The framing of every socket and pipe the host serves RPC over.
    pub framing: tddy_stdio_contract::Framing,
}
```

`packages/tddy-session-lifecycle/testing/src/lib.rs`:

```rust
/// A host's assembly for a test: the sandbox fixture, the stub git and the test framing.
pub fn a_host_assembly() -> HostAssembly {
    HostAssembly {
        sandbox: tddy_sandbox_testing::a_sandbox_ports(),
        git: tddy_workspace_bins::git_stub::git_resolver(),
        framing: tddy_stdio_testing::framing(),
    }
}
```

Both parts join the root `BUILD.bazel` lists, the workspace members, `crates.json` and `Cargo.lock`, and get a `README.md`.

### 2. The host

`svc_host_builders.rs`:

```rust
pub fn new(
    fs: Arc<dyn tddy_fs_contract::Fs>,
    config: DaemonConfig,
    sessions_base_for_user: tddy_daemon_kernel::SessionsBaseResolver,
    tddy_data_dir: PathBuf,
    user_resolver: tddy_daemon_kernel::SessionUserResolver,
    spawn_client: Option<(spawn_worker::SpawnClient, i32)>,
    spawn_backend: tddy_spawn::supervisor_client::SpawnBackendChoice,
    peer_routing: PeerRouting,
    operator_channel: SharedOperatorChannel,
    cli_manager: Arc<CliSessionManager>,
    coding_agents: Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
    assembly: HostAssembly,
) -> Self
```

It takes the value apart without `..`, so a field added later does not compile until the host uses it. The host keeps its field
`sandbox_ports` and gains `git: GitResolver` and `framing: Framing`.

| Place | Today | Becomes |
|---|---|---|
| `stores.rs`, `default_agent_tool_sockets(fs)`, `build_host_stores(fs)` | `tddy_stdio::framing()`, four times | a second parameter `framing: &Framing` |
| `svc_host_builders.rs`, `with_host_session_stop_watch_interval` | `tddy_stdio::framing()` | `self.framing` |
| `handler_state.rs`, `git()` | `git_resolver()` | `Arc::clone(&self.git)` |
| `handler_state.rs` (4 `git:` fields), `svc_session_files_ports.rs` (1) | `git_resolver()` | `self.git()` |
| `svc_close_session.rs`, `svc_conversation_worktree_wiring.rs` | `resolved_git_program()` | `(self.git)()` |
| `svc_trunk_watch_wiring.rs` | the same | `(self.host.git)()` |
| `handler_state.rs`, `connection_service.rs` | `pub fn git_resolver()` and its re-export | gone |

Each call keeps its place and its refusal. A `GitProgramError` becomes an `io::Error` with the same words, so no message changes.

Free functions get the resolver as a parameter, and stay at seven or fewer:

| Function | Parameters after |
|---|---|
| `conversation_worktrees::conversation_worktrees_in` | 7 |
| `conversation_worktrees::plan_conversation_worktree` | 6 |
| `worktree_reads::read_host_worktree_for_user` | 7 |
| `worktree_reads::remove_conversation_worktree_without_base_for_user` | 6 |
| `worktree_reads::read_local_worktree` | 4 |
| `worktree_reads::local_branch` | 2; it takes the `GitProgram` its caller has resolved |

Callers: `close_plan.rs`, `close_task.rs`.

### 3. The exec tools and the headless launcher

`LocalExecTools::new` has seven parameters and needs two more, so it takes a struct. It has two callers: `local_exec_tools()` and
`local_exec_tools_user_shell_unit_tests.rs`.

```rust
pub(crate) struct LocalExecToolsPorts {
    pub(crate) task_registry: Arc<dyn Tasks>,
    pub(crate) workspace_sandboxes: Arc<WorkspaceSandboxRegistry>,
    pub(crate) workspace_sandbox_provisioner: Arc<dyn WorkspaceSandboxProvisioner>,
    pub(crate) jail_relaunch: Arc<JailRelaunch>,
    pub(crate) hosted_agent_clones: Arc<HostedAgentClones>,
    pub(crate) user_shells: Arc<dyn UserToolShells>,
    pub(crate) ssh_shells: Option<Arc<dyn SshShells>>,
    pub(crate) git: GitResolver,
    pub(crate) fs: Arc<dyn Fs>,
}
```

- `svc_host_builders/svc_git_port_builders.rs` or a new sibling: `pub fn with_ssh_shells(self, shells: Arc<dyn SshShells>) -> Self`, over a slot
  `ssh_shells` of `HostInstalls`, with `debug_assert_rpc_families_not_installed` as its neighbours have.
- `route_tool`, a session with an `ssh_config_host`: `session_shell(…, &*ssh_shells)`; with none installed, `refused("this host has no ssh shells
  installed, so a tool cannot run on ssh host …")`. Never the local worktree.
- `route_tool`, a session with no host: `tddy_tool_engine::shell::LocalShell::with_fs(root, fs)`, which is what `session_shell` returns for an
  empty alias. It needs no ssh shells, so a host without them still runs local tools.
- `DaemonCodingAgentLauncher::with_headless_wiring(self, config: DaemonConfig, data_dir: PathBuf, git: GitResolver)`, kept in `HeadlessWiring`: git is used only by a
  headless plan (`record_written_files`). `DaemonLauncherDeps` gains `git: GitResolver`. Callers: `for_daemon`, two in `headless_tests.rs`, and the two
  `headless_*_from_spec_acceptance` suites. `DaemonCodingAgentLauncher::new` does not change, nor do its callers in `tddy-daemon-rpc`.
- Paths: `RemoteShell`, `ExecRequest` and the rest come from `tddy_remote_shell_api::api`.

### 4. The programs

`tddy-daemon/src/runtime/mount_host.rs`, which names all three implementations already:

```rust
HostAssembly {
    sandbox: sandbox_ports,
    git: Arc::new(|| tddy_git_exec::resolved_git_program().map_err(Into::into)),
    framing: tddy_stdio::framing(),
}
// …
.with_ssh_shells(Arc::new(tddy_remote_shell::OpenSshShells))
```

and the same resolver in `daemon_launcher_deps`. `mount_entries.rs` builds that closure too: one private function of `runtime` for the three.
`telegram_ports.rs` calls `tddy_git_exec::resolved_git_program()`.

`mount_host.rs` is the only production caller of `DaemonSessionHost::new`, so no other program changes.

### 5. Tests

- The 258 sites, as above. `test_host`, `test_host_with_config`, `test_service`, `test_service_with_config`, `signing_test_host`, `signing_test_host_as` of
  `tddy_session_lifecycle::test_util`, and the three of `tddy_daemon_rpc::test_util`, take `assembly: HostAssembly` in place of `sandbox_ports`. So do the local
  helpers of five suites of `tddy-daemon-rpc/whole/worktree-tests` (`orchestrator_base_freshness`, `orchestrator_reach`, `project_home_session_tools`,
  `workspace_sandbox_resume`, `workspace_tool_sandbox`).
- Five sites with the real sandbox write `HostAssembly { sandbox: Arc::new(SandboxEffects).ports(), ..a_host_assembly() }`:
  `approval_round_trip_through_the_tool_client`, `in_jail_conversation_acceptance`, `remote_codebase_clone_placement_acceptance` (2),
  `remote_managed_worktree_cross_host_acceptance`.
- `whole/tools-cli-tests` runs the real `tddy-tools` against a host's socket: its two hosts keep the real framing,
  `HostAssembly { framing: tddy_stdio::framing(), ..a_host_assembly() }`.
- `tddy_git_exec::git_command()` in five unit-test files (`headless_tests`, `jail_relaunch_unit_tests`, `workspace_sandbox_roster_dispatch_unit_tests`,
  `stack_child_spawn_tests`, `stack_child_spawn_agent_tests`) becomes `tddy_workspace_bins::git_stub::command()`: the same program under `TDDY_GIT_BIN`.
- `tddy_stdio::framing()` in `user_socket_tests.rs`, `tests/deleted_jail_recording.rs` and `tests/cursor_cli_support/mod.rs` becomes `tddy_stdio_testing::framing()`.
  The two `StdioEndpoint::from_duplex` clients of `user_socket_tests.rs` become `framing().open(…)`: run `connection.run` on a task, call through
  `connection.client`.
- `tests/target_tab_support/fake_target_shells.rs` runs its stand-in target's commands with the real `LocalShell`. It gets a private helper of its own, about 40
  lines: `/bin/sh -c <command>` with three pipes and `kill_on_drop`, for `exec` (with the request's stdin and deadline) and `exec_streamed`. The file
  implements `RemoteShell` for its double already.
- `tddy-telegram-control/whole/wiring-tests/tests/support/telegram_ports.rs`: `tddy_workspace_bins::git_stub::git_program()`.
- New unit test, in `local_exec_tools_user_shell_unit_tests.rs`: a tool call of a session on an ssh host is refused by name, and runs nothing locally, when
  no ssh shells are installed. A second one asks a double for the shell of the session's alias.
- No suite moves and no assertion changes. Compare test names before and after.

### 6. Manifests and docs

- `tddy-session-lifecycle/BUILD.bazel`: out `tddy-git-exec`, `tddy-stdio`, `tddy-remote-shell`; in the edges of _Boundaries_. `Cargo.toml`: out `tddy-git-exec` and
  `tddy-stdio`; the two lines for `tddy-remote-shell` stay.
- Afterwards `grep -rnE '\btddy_(git_exec|stdio|remote_shell)::' packages/tddy-session-lifecycle/{src,tests}` finds nothing.
- `docs/module-layout.md` of the crate; the code-issue records of `svc_host_builders.rs`, `test_util.rs` and `close_plan.rs` if their counts move.

### Checks before a push

- `//tools/flat-dependencies:all` with the rows gone; `//packages/tddy-daemon:test-test_placement` and `test-unbundle_endpoint`.
- `bazel test` on `:all` of every package in the table, in batches of about 10 targets. The LiveKit suites of `tddy-daemon` and
  `session_sync_livekit_acceptance` against the shared server.
- `scripts/run-ci-script-checks.sh`. The lost-tests check.

## Decisions

- **One value in place of `sandbox_ports`, not one more argument.** Every caller, `test_util` included, hands that argument over already, nearly always as
  one fixture call. So the signature keeps its length and a site changes one expression. Three more arguments would change the same sites with
  three expressions each.
- **The value is in a contract, and its fixture in a library for tests.** A library for tests may depend on libraries and contracts only. With the struct in
  `tddy-session-lifecycle`, no shared fixture could build it, and each of 206 files would spell out its fields. Cost: two small packages. **This is
  the point to challenge in review.**
- **`user_dirs` is left out of the value**, against the suggestion of #1685. `UserDirs` is a trait of `tddy-daemon-kernel/api`, an interface, and a contract may
  not name one. The reason given for it, to edit the call sites once, is met another way: a later field changes the struct, the fixture, `mount_host.rs`, and no
  call site. And it would be half an injection: outside `handler_state.rs` the crate resolves user directories in seven more files, through the kernel's free functions or
  `OsUserDirs`, so a host given another `UserDirs` would answer with two. The node that cuts P289 does all of it, once `UserDirs` is in a contract.
  `DaemonSessionHost::user_dirs()` of #1685 stays as it lands.
- **The ssh shells are a builder.** `SshShells` is in `tddy-remote-shell/api`, so it cannot be in the value either, and moving it to the contract would change
  `tddy-remote-shell`. The objection of #1611 to a `with_git` does not hold here: a missing shell is an error in the tool's answer, not an empty read.
- **P299 and P531 are in.** Their tests need no move: `tddy-stdio-testing` has the port and a client, and one support file gets a local
  shell of its own. No new manifest names `tddy-remote-shell`.
- **The suites run on the test framing.** That is what the suites of `tddy-toolcall`, `tddy-cli-sessions`, `tddy-daemon-kernel` and `tddy-agent-launch` do, and
  `tddy-stdio`'s own `test_framing_interop` holds the two to the same bytes. `whole/tools-cli-tests` and the daemon keep the real one.
- **Self-review of the contract:** three rows, three edges. Each name the crate takes from the three implementations, in `src/` and `tests/`, has an end in steps 2, 3 and 5.
  The signatures were written by reading the code and were not compiled.

## TODO

- [ ] Steps 1 to 4.
- [ ] Step 5.
- [ ] Step 6; guard green with the rows gone; changelog entries.
