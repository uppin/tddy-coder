# Flat dependencies, tranche 4: terminal, PTY and remote-shell callers behind apis (#flat-t4 8)

**Type**: Refactor
**Complexity**: 5/5

## Responsibility
Seven cuts, one PR. Values and port traits go into apis. Everything that spawns or does I/O stays where it is,
and the program's wiring passes it in.
1. **tddy-pty gets an `:api`** (`tddy_pty_api`): the spawn values, `PtyRegistry` and the `PtySpawner` port. The
   port's implementation `NativePtySpawner` stays in tddy-pty. It also gets a **library part `tddy-pty-terminal`**
   (`packages/tddy-pty/terminal`) holding `strip_resize` (the OSC resize codec) and `terminal_writer`.
2. **tddy-terminal-rpc gets an `:api`** (`tddy_terminal_rpc_api`): the control-lease values, the terminal kinds,
   `TmuxSession`, `snapshot_and_subscribe` and `PtyRelayConfig`. The os-user PTY wrapper (`pty_runtime::PtyRuntime`)
   moves to its only caller, tddy-cli-sessions. The local PTY relay takes a `PtySpawner`.
3. **tddy-remote-shell's `:api` gains the `SshShells` port** (opens the OpenSSH transport to a Host alias). Its
   implementation `OpenSshShells` stays in tddy-remote-shell. tool-engine and worktree-service take the port,
   and use the api and the redact library for everything else.
4. Tests that need a real transport or PTY move to wiring-tests packages. No test is weakened.

## Rows cut
P66 cli-sessions→terminal-rpc · P368 tool-engine→remote-shell · P382 tools→terminal-rpc · P407
worktree-service→remote-shell · P506 sandbox-runner→pty · P557 terminal-rpc→pty · T27 service→terminal-rpc.

**Restored (not cut): P344 spawn→remote-shell, P434 cli-sessions→pty**. See Decisions.

## Boundaries
- Classes touched: deep `tddy-pty`, `tddy-terminal-rpc`, `tddy-remote-shell`, `tddy-cli-sessions`, `tddy-tool-engine`,
  `tddy-worktree-service`, `tddy-sandbox-runner`, `tddy-tools`, `tddy-service`, `tddy-session-lifecycle`. Wiring:
  `tddy-daemon`, `tddy-tools-cli`. New: interfaces `//packages/tddy-pty/api`, `//packages/tddy-terminal-rpc/api`;
  library `tddy-pty-terminal`; tests-only `tddy-worktree-service-whole-wiring-tests`. The existing
  `tddy-tool-engine-whole-wiring-tests` gets one more test file. **Adds no deep→implementation edge and no allowlist row.**
  session-lifecycle already has `P299 → tddy-remote-shell` and gets one more use of it (step C3).
- Out of scope: P344, P434, P443 coder→pty, P421 agent-launch→pty, P21/P299 (remote-shell), P33/P82/P150/P312
  (terminal-rpc). tddy-tool-engine is already over 10k (11,871 prod). This PR takes about 10 lines out of it, so no
  treatment applies. TE1 owns its split. Other sizes (`lines.py`, prod): pty 837, terminal-rpc 2,557, cli-sessions
  4,914, worktree-service 6,115. Each moves by ±300 at most, and none comes near 10k.
- Cargo: when a crate imports only an `:api`, it keeps the implementation's Cargo entry as a stand-in, because
  the api has no manifest (precedent #1473, #1540). A crate that imports nothing of it drops the entry.
  A library part gets a real Cargo entry.

## Dependencies
None blocking. Files shared with parallel nodes, so whoever lands second rebases:
`tddy-sandbox-runner/src/runner.rs` (SB2 #1544, T1 #1540); `tddy-tool-engine/{BUILD.bazel,Cargo.toml}` (T1 #1540, TE1);
`tddy-tools/{Cargo.toml,BUILD.bazel}` and `tddy-tools-cli/src/main.rs` (SB2: main.rs:356, ours :358);
`tddy-daemon/src/runtime/mount_entries.rs` (SB2: :276, ours :215); root `Cargo.toml`, root `BUILD.bazel`, `crates.json`.

## Plan
All lines are at master `d9d2da8b9` (after #1487 put tddy-pty and terminal-rpc on the `Tasks` port). "api path" means `tddy_<crate>_api::api::X`. The implementation re-exports
every moved name at its old path (`pub use tddy_<crate>_api::api; pub use api::{…};`), so unlisted callers stay
as they are.

### A. tddy-pty: api, library part, port (P506, P557)
A1. New library part `packages/tddy-pty/terminal`: Cargo `tddy-pty-terminal`, lib `tddy_pty_terminal`, deps
    `bytes`, `anyhow`, `portable-pty`, `[target.'cfg(unix)'] libc`. Move the following verbatim:
    `src/resize.rs` (`pub fn strip_resize(data: &[u8]) -> (Option<(u16, u16)>, Bytes)`, resize.rs:15) and
    `src/terminal_writer.rs` (`pub fn terminal_writer(master: &dyn MasterPty) -> anyhow::Result<Box<dyn Write + Send>>`,
    terminal_writer.rs:14), with `tests/terminal_writer.rs`. Its `lib.rs` has `pub mod resize; pub mod terminal_writer;
    pub use resize::strip_resize; pub use terminal_writer::terminal_writer;`. Register it in root `Cargo.toml`
    members, in root `BUILD.bazel` (cargo-files list and package list, as `tddy-remote-shell/redact` is,
    BUILD.bazel:247,334), in `crates.json` as `library`, with a README, and in the `Cargo.lock` package entry.
    In tddy-pty `lib.rs:13,16,24,28`, replace the modules with `pub use tddy_pty_terminal::{resize, strip_resize,
    terminal_writer};`. Note that the module and the fn share the name, as they do today. `runtime.rs:619` keeps
    `crate::terminal_writer::terminal_writer`.
A2. New `packages/tddy-pty/api` (`tddy_rust_api(crate_name = "tddy_pty", crates = ["bytes", "portable-pty", "tokio"],
    proc_macro_crates = ["async-trait"], deps = ["//packages/tddy-task/api", "//packages/tddy-task/terminal:tddy-task-terminal"])`,
    the same two deps tddy-pty has today, `tddy-pty/BUILD.bazel:6-7`). Move these verbatim: `runtime.rs:29-31`
    DEFAULT_TERM_ROWS/COLS, `:53-67` PtySpawnSpec, `:70-79` PtyEnvBase, `:85` PtyExitHook, `:87-92` PtyReady;
    `registry.rs:11-81` PtyControl and PtyRegistry, while its test `:83-122` stays in tddy-pty as
    `tests/pty_registry.rs`, because it opens a real pty; `exit_status.rs:10` REPORTED_EXIT_TAIL_BYTES and `:29-75`
    ExitCodeInOutput, whose `read_from_capture` (`:62`) becomes `pub` because runtime.rs calls it across crates.
    The `ExitCodeInOutput` tests of `exit_status.rs:79-` move too. `task_status_of` (`:14`) stays.
    Imports, as tddy-pty writes them today: `TaskId`, `TaskStatus`, `TaskHandle`, `Tasks` come from
    `tddy_task_api::api` (`tddy-task/api/mod.rs:15-22`, `pub use tddy_task_contract::{…Tasks…}` and
    `pub use tddy_task_handle::{…TaskHandle, TaskId…TaskStatus…}`), and `TerminalCapture` from `tddy_task_terminal`
    (`tddy-task/terminal/src/lib.rs:16-19`). Add the port, which replaces
    `PtyRuntime::spawn_with_exit_hook(tasks: &dyn Tasks, pty_registry: &PtyRegistry, spec: PtySpawnSpec, ready_tx:
    oneshot::Sender<Result<PtyReady, String>>, exit_hook: Option<PtyExitHook>) -> Arc<TaskHandle>` (runtime.rs:109):
    `#[async_trait] pub trait PtySpawner: Send + Sync { async fn spawn_with_exit_hook(&self, tasks: &dyn Tasks,
    pty_registry: &PtyRegistry, spec: PtySpawnSpec, ready_tx: oneshot::Sender<Result<PtyReady, String>>, exit_hook:
    Option<PtyExitHook>) -> Arc<TaskHandle>; }`
    tddy-pty: `has_api = True`, and `lib.rs` re-exports each moved name at `tddy_pty::` and `tddy_pty::runtime::` /
    `::registry::` / `::exit_status::` (cli-sessions uses `tddy_pty::runtime::{PtyReady, DEFAULT_TERM_*}`).
A3. tddy-pty already takes `&dyn Tasks` (#1487). In the new `src/spawner.rs`, `pub struct NativePtySpawner;`
    implements `PtySpawner` by delegating to `PtyRuntime::spawn_with_exit_hook` (runtime.rs:109), and is
    re-exported from `lib.rs`. `adopt_with_exit_hook` (`:137`) is unchanged.
A4. sandbox-runner (P506): `runner.rs:63` becomes `use tddy_pty_terminal::strip_resize as strip_resize_escape;`,
    and `:1179` becomes `tddy_pty_terminal::terminal_writer(…)`. In BUILD/Cargo, `//packages/tddy-pty` is
    replaced by `//packages/tddy-pty/terminal:tddy-pty-terminal` (Cargo `tddy-pty-terminal = { path = "../tddy-pty/terminal" }`).

### B. tddy-terminal-rpc: api, the wrapper moves out, the relay takes the port (P66, P382, P557, T27)
B1. New `packages/tddy-terminal-rpc/api` (`crate_name = "tddy_terminal_rpc"`, crates `bytes`, `tokio`, deps
    `//packages/tddy-rpc`, `//packages/tddy-task/handle:tddy-task-handle`). Move these verbatim: `service/ports.rs:24-38`
    ControlClaim and ControlChange, `:95-103` TmuxSession; `service/ports/terminal_kind.rs:62-76`, the five
    `*_KIND` consts; `session.rs:17-44`, `unsized_screen_refusal` (now `pub`) and `pub fn snapshot_and_subscribe(capture:
    &Mutex<TerminalCapture>, subscribe: impl FnOnce() -> broadcast::Receiver<Bytes>) -> Result<(ScreenSnapshot,
    broadcast::Receiver<Bytes>), tddy_rpc::Status>`; `pty_relay.rs:43-82` PtyRelayConfig. Re-export them at
    `crate::service::…` (via ports.rs `pub use`), `crate::session::…` (`bridge.rs:412` keeps
    `crate::session::unsized_screen_refusal`), `crate::pty_relay::PtyRelayConfig` and `lib.rs:56-63`.
    `has_api = True`.
B2. Move the os-user wrapper to tddy-cli-sessions: `pty_runtime.rs:47-218` (PtySpawnSpec at :50, PtyRuntime at :74
    with `spawn` :77 and `spawn_with_exit_hook` :89, FailedSpawnBody, ResolvedArgvEnv, resolve_final_argv_env{,_as}
    :159-217) and its tests `:219-424` go into the new
    `tddy-cli-sessions/src/pty_runtime.rs` (`pub mod pty_runtime;` in `lib.rs`). They call `tddy_pty::PtyRuntime`
    as before (P434 stays), with `crate::tddy_user_config::spawn_path_extra_for_home` replaced by
    `tddy_daemon_kernel_privilege::spawn_path_extra_for_home` (re-exported at `tddy-terminal-rpc/src/tddy_user_config.rs:8-10`).
    terminal-rpc's `pty_runtime.rs` keeps only `:1-28` (the privilege re-exports, so
    `tddy_session_lifecycle::pty_runtime::ResolvedPtyUser` stays valid: `session-lifecycle/src/lib.rs:89`) and
    `pub use tddy_pty_api::api::{PtyReady, DEFAULT_TERM_COLS, DEFAULT_TERM_ROWS};`.
B3. `local_pty_relay.rs:24` `run(argv, cwd, env, tasks: Arc<dyn TasksFactory>)` gains `pty: Arc<dyn PtySpawner>`
    after `tasks`. `spawn_local_pty_task` (`:83`) takes it too, and `:102` becomes `pty.spawn_with_exit_hook(&*registry,
    &pty_registry, spec, ready_tx, None)`. `:16`, `:88` and `:98` use api paths. `pty_relay.rs:97`
    `run_pty_relay(config, connector, tasks)` gains `pty: Arc<dyn PtySpawner>`, passed through `run_local_pty`
    (`:130-132`). In BUILD, `//packages/tddy-pty` (`:8`) is replaced by `//packages/tddy-pty/api`. Move
    `tests/local_pty_relay.rs` to `tddy-tools-cli/tests/`, passing `Arc::new(tddy_pty::NativePtySpawner)`.
B4. cli-sessions (P66): `cli_session_manager.rs:34,48`, `control_lease.rs:2-3`, `terminals.rs:12`, `pty_spawn.rs:21`,
    `tmux.rs:44` and `pty_terminal_service.rs:149` take api paths. `pty_spawn.rs:19,23` become
    `crate::pty_runtime::{PtyRuntime, PtySpawnSpec}`. In BUILD, `//packages/tddy-terminal-rpc` is replaced by
    `//packages/tddy-terminal-rpc/api`.
B5. tools (P382): delete `tddy-tools/src/pty_relay.rs:135-143` (`run_pty_relay`), make `into_config` (`:146`)
    `pub`, and import `PtyRelayConfig` from the api (`:42`). tools-cli `main.rs:358-364` becomes
    `tddy_terminal_rpc::pty_relay::run_pty_relay(s.into_config(), connector, <the TasksFactory it passes today>,
    Arc::new(tddy_pty::NativePtySpawner)).await?`. If tddy-tools no longer names `tddy_task_contract`, drop that dep.
    tools-cli BUILD gains `//packages/tddy-terminal-rpc` and `//packages/tddy-pty`. tools BUILD replaces
    terminal-rpc with its api.
B6. T27: in `tddy-service/BUILD.bazel:25`, `//packages/tddy-terminal-rpc:proto` becomes the file label
    `//packages/tddy-terminal-rpc:proto/terminal_session.proto`. terminal-rpc's BUILD replaces the filegroup at
    `:26-31` (its only user) with `exports_files(["proto/terminal_session.proto"])`. The guard drops file
    labels (`graph.py:47-49`). The test reads only that file (`unbundle_service_split.rs:330`).

### C. remote-shell: SshShells port; tool-engine and worktree-service on the api (P368, P407)
C1. In `tddy-remote-shell/api/mod.rs`, add a port that replaces `SshShell::new(alias: impl Into<String>) -> Self`
    (`src/ssh.rs:29`): `pub trait SshShells: Send + Sync { fn ssh_shell(&self, alias: &str) -> Arc<dyn RemoteShell>; }`.
    Add the impl `pub struct OpenSshShells;` in `src/ssh.rs` (`Arc::new(SshShell::new(alias))`), and re-export
    `OpenSshShells` and `SshShells` from `lib.rs:28-34`. Proof of api paths: `api/lib.rs:7` `pub mod api;` and
    `api/mod.rs:5-9` `pub use tddy_remote_shell_contract::{…ExecOutput, ExecRequest, FileMode, RemoteShell,
    ShellStdin, StreamedExec, StreamedExit…}`. Redact: crate `tddy_remote_shell_redact`, `redact/src/lib.rs:8`
    STDERR_TAIL_CHARS, `:17` scrub_credentials, `:150` tail, `:163` command_head.
C2. tool-engine: `start_ledger/progress_fold.rs:51,61-63` and `start_ledger/remote_calls.rs:65,69` become
    `tddy_remote_shell_redact::…`. `shell.rs:15,117,133,165` become api paths. Delete `RemoteShell::new`
    (`shell.rs:121-128`). `session_shell(fs, local_root, ssh_config_host: &str)` (`:258`) gains
    `ssh: &dyn SshShells`, and its remote arm (`:266`) becomes `RemoteShell::over(ssh.ssh_shell(ssh_config_host),
    root)`. In BUILD, `//packages/tddy-remote-shell` is replaced by `//packages/tddy-remote-shell/api:api` and
    `//packages/tddy-remote-shell/redact:tddy-remote-shell-redact`. Drop `tests/remote_shell_exec_acceptance.rs`
    from `nonhermetic_tests`.
C3. session-lifecycle `connection_service/local_exec_tools.rs:189,200` pass `&tddy_remote_shell::OpenSshShells`.
C4. tool-engine tests: move `remote_shell_exec_acceptance.rs:22-88` (StandInBuildbox and the first test) and
    `:123-167` (`RemoteShell::new` becomes `RemoteShell::over(Arc::new(SshShell::new(…)), …)`) to
    `tests/remote_shell_over_ssh_acceptance.rs` in the existing `packages/tddy-tool-engine/whole/wiring-tests`
    (on master since #1487, `tddy-tool-engine-whole-wiring-tests`). It gains dev deps `//packages/tddy-remote-shell`
    and `//packages/tddy-task/contract:tddy-task-contract` (for `MemTasks`: copy the `registry()` helper at `:19`, and
    `TARGET_WORKTREE` at `:24` if the staying tests still use it), and `nonhermetic_tag = "host-tools"` for that file. The test at `:187` passes a test-local `SshShells`
    returning `InMemoryShell`. The other `tddy_remote_shell::` names become api paths.
C5. worktree-service: `RealPackSpawner` (`child_relay.rs:36-39`) gains `pub ssh_shells: Option<Arc<dyn SshShells>>`.
    `GitChildRelay::spawn_pack_verb(git, execution, argv, env)` (`:84`) gains `ssh_shells: Option<&dyn SshShells>`
    after `git`. The Remote arm (`:95-107`) uses `ssh.ssh_shell(ssh_config_host)`, and `None` there is
    `Status::failed_precondition("this remote-git service packs locally only")`.
    `new_with_pack_execution_resolver` (`remote_git_service.rs:214`) gains `ssh_shells: Arc<dyn SshShells>` before
    `fs` (Some). `new` (`:196`, local-only resolver) passes None. The daemon `mount_entries.rs:215` passes
    `Arc::new(tddy_remote_shell::OpenSshShells)`. Every other `tddy_remote_shell::` name in src becomes an api path:
    `remote_git_service.rs:452`, `worktree_loss.rs:17`, `target_worktree_stats.rs:18`,
    `child_relay.rs:117,146,154,156,267`, `bazel_cache.rs:16`, `service/host.rs:172`,
    `target_worktrees.rs:20,143,156,256,290`, `pumps.rs:157`. In BUILD, the implementation is replaced by the api.
C6. worktree-service tests: `remote_git_livekit_acceptance.rs:115,119` and `remote_git_ssh_serve_acceptance.rs:80`
    (pass None) stay. These move to the new `packages/tddy-worktree-service/whole/wiring-tests`:
    `target_worktree_actions_acceptance.rs` and `target_worktree_stats_acceptance.rs` (host-tools, with
    `target_session_support/`), `worktree_loss.rs` (LocalShell), and `remote_git_ssh_clone_acceptance.rs` (passes
    `Some(&OpenSshShells)`). Their dev deps come from their `use` lines (core, daemon-kernel api/config, fs-testing,
    rpc, service-interface, testing-commons, workspace-bins, remote-shell, remote-shell-testing, worktree-service).
    Update every `bazel/acceptance/*.txt` that names a moved test's label.

### D. Contract
D1. Delete the 7 row files and their `LOCKED_ROWS` lines (as #1488 and #1540 did).

## Verification
Bazel only, scoped (node-brief Gates): the `-Dwarnings` build of each changed package and its rdeps,
`//tools/flat-dependencies:all`, the hermetic structure tests of the touched packages, `scripts/run-ci-script-checks.sh`,
and `rustfmt --edition 2021 --check` on the changed files.

## Decisions
- **P344 spawn→remote-shell is restored, not cut.** `OsUserShell` (`tddy-spawn/src/os_user_shell.rs:32-36`) runs its
  forked commands through remote-shell's local-child pump (`run_to_end`, `stream`, `ChildOutput`,
  `tddy-remote-shell/src/child.rs:56,66,133`), which spawns and does pipe I/O, so it cannot go into an api or a library.
  Putting it behind a port means changing `OsUserShell::new` (`:72`), whose 7 production callers are
  `tddy-agent-launch` (`clone_planner.rs:183`, `session_ssh_key.rs:59`, `target_start_agent.rs:393`),
  `tddy-session-lifecycle` (`user_tool_shells.rs:68`), `tddy-session-split` (`service_util.rs:124`), `tddy-spawn`
  (`brokered_user_runner.rs:135`) and the daemon. Each deep caller would have to carry the port down from the daemon
  wiring through its own constructors. The other option is copying about 120 lines of the pump into tddy-spawn.
  Both are a node of their own, not part of this one. Proposed follow-up: "OsUserShell takes a child-runner port".
- **P434 cli-sessions→pty is restored, not cut.** `CliSessionManager` spawns and adopts real PTYs
  (`pty_spawn.rs:204,303`). It is constructed in about 195 files across 11 crates (`CliSessionManager::new` /
  `with_task_registry`, `cli_session_manager.rs:163,168`), mostly tests of deep crates (session-lifecycle,
  daemon-rpc, agent-launch, telegram-control, session-split). With an injected `PtySpawner`, every such test that
  spawns a PTY would need `tddy-pty` itself, which is a new `T` edge (forbidden). Each one would have to move to
  a wiring-tests package. That is a split-sized refactor, not a product decision. Proposed follow-up: "cli-sessions
  takes the PtySpawner (spawn + adopt) from the daemon wiring". The `tddy-pty/api` port this PR adds is where
  `adopt_with_exit_hook` joins it.
- **`strip_resize` and `terminal_writer` go into a library part, `tddy-pty-terminal`.** `strip_resize` is a pure codec.
  `terminal_writer` keeps no state and takes no decision. It duplicates a descriptor the caller already owns
  (`F_DUPFD_CLOEXEC`) and wraps it, and the caller does the writes. The alternative, a port injected into the
  runner, would change `run_sandbox_runner` / `run_exec_plan`, which SB2 and T1 are also changing, and their test
  callers in daemon-sandbox would need tddy-pty.
- **`PtyRegistry` goes into the pty api** as a value type with its own methods. `resize` calls the `MasterPty` trait
  object the implementation put in it. This is the same reasoning that keeps `TaskHandle` in the task library.
- **`snapshot_and_subscribe` goes into the terminal-rpc api.** It does lock-ordering over a capture and a broadcast,
  with no I/O. `TerminalSession`'s default method already delegates to it.
- **The os-user `PtyRuntime` wrapper moves to cli-sessions**, its only caller, instead of going behind a port.
- **T27 is cut by naming the proto file**, not the filegroup. A test that reads a file has no implementation edge.
- **`LOCKED_ROWS` lines are deleted with the row files**, following #1488 and #1540 (the guide's "never edited"
  sentence is out of date).
