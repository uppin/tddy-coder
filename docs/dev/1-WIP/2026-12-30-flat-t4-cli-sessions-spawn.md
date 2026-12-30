# flat-t4 n62: CLI sessions off the spawn implementation (#flat-t4 62)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-cli-sessions` stops depending on `tddy-spawn`. It keeps `tddy-spawn/api`, which it already names.
- `tddy-spawn/api` gains one port, `UserTerminals`: opening a terminal as another OS user where this
  process may not become that user.
- The existing port `UserProcesses` (n29) gains one method, `run_output_as_user`, for a run from this
  process whose three outcomes the caller tells apart.
- `tddy-spawn` implements both. The daemon hands in the terminals; the session host hands in the
  processes. No behaviour changes.

## Rows cut

P65 `tddy-cli-sessions` -> `tddy-spawn`. It is the node's only row.

## Boundaries

- No new edge between deep modules and no allowlist row. `tddy-spawn/api` gains the interface
  `//packages/tddy-task/api` (as `tddy-pty/api` has it) and the crates `anyhow` and `async-trait`, all
  already in the repository.
- Out of scope: P8, P282 and P317 (callers of `tddy-cli-sessions`, n71 and later), P434 (`tddy-pty`,
  n46b), P59 (`tddy-core`, n25b), P30 (`tddy-agent-launch`, n77), P308 (`tddy-session-lifecycle`, n82)
  and P359 (`tddy-telegram-control`, n63).
- **Signals stay as they are.** `PtyHandle::supervisor_socket` keeps its type. `tddy-agent-launch`
  reads it in `svc_signal_session.rs` and `stop_target.rs` and signals through `tddy-spawn`; n77 owns that.
- **No remote-shell item is moved, cut or changed**, and nothing in the new port names SSH, Coder or a shell.
- No per-user service work.

## Prerequisites

Standing records this node touches. None is claimed by an open PR, and none is absorbed:

- [complexity: spawn_tool_on](../../../packages/tddy-cli-sessions/docs/code-issues/complexity-pty-spawn-spawn-tool-on.md):
  one local changes type; the function must not grow.
- [oversized-file: pty_spawn](../../../packages/tddy-cli-sessions/docs/code-issues/oversized-file-pty-spawn.md):
  `spawn_supervised_tool` loses its socket clones and should shrink by a few lines.
- `svc_host_builders.rs` is 498 lines in all, so the one line it gains keeps it within 500.
- [Follow-ups of the as-user process port](../todo/2026-12-30-as-user-process-port-follow-ups.md) stay open.

## Placement

**Streak:** `#flat-t4`, node 62
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/cli-sessions-spawn`
**Why standalone:** its needs n29 (#1599) and n30 (#1596) are on master.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n29 #1599 (merged) | `UserProcesses`, `UserRunOutput` in `tddy-spawn/api` | adds one method; `tddy-cli-sessions` holds the port | change the other methods |
| n30 #1596 (merged) | `Supervisors` and `SupervisorCalls` in `tddy-supervisor/api` | `tddy-spawn`'s implementation keeps using them | name the supervisor's api in `tddy-cli-sessions` |
| n46 #1601 (merged) | `P421` only | nothing: P65 does not need the PTY port | cut `P434` |

Overlaps with open work. Whoever lands second rebases:

- **#1598** (n26, usage): `packages/tddy-spawn/BUILD.bazel` and `Cargo.toml`, `svc_host_builders.rs`,
  `mount_host.rs`.
- **#1602** (n59, worktree and changeset ports): `mount_host.rs`.
- **#1609** (n56, workflow engine) edits `tddy-cli-sessions/src/session_toolcall.rs`, which this node does not.
- **#1612** (n63, draft): needs a different port, `SessionSpawner`, which starts a session's *process*
  and not a terminal. Shared text: `packages/tddy-spawn/api/mod.rs`, its `BUILD.bazel` and
  `docs/spawning-as-another-user.md`. Each adds a module of its own.

n71 needs this node.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P65.json`, so `guard_test` fails on exactly that edge until
`/green` cuts it. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** ready now.
**Greenable independently:** yes.
**Blocks:** n71, and through it n77.

## Plan

### 1. Every use of `tddy-spawn` in `tddy-cli-sessions`

| Item | Where | Becomes |
|---|---|---|
| `brokered_user_runner::BackendUserRunner` | `src/tmux.rs`: `USER_RUNNER`, `set_user_runner`, `brokered_runner`, `list_tmux_sessions_with_runner` | `dyn UserProcesses` |
| `spawner::run_output_as_user` | `src/tmux.rs`: `list_tmux_sessions_with_runner`, `run_tmux_as_user` | `UserProcesses::run_output_as_user` |
| `supervisor_client::SpawnBackendChoice` | `src/cli_session_manager.rs`: field `spawn_backend`, `with_tasks`, `set_spawn_backend`, `supervised_pty_backend_for` | `Option<Arc<dyn UserTerminals>>` |
| `supervisor_pty::spawn_pty_via_supervisor` | `src/cli_session_manager/pty_spawn.rs` | `UserTerminals::open` |
| `supervisor_pty::wait_for_supervised_pty_exit` | the same | `UserTerminals::wait_for_exit` |
| `supervisor_pty::stop_supervised_pty` | the same | `UserTerminals::stop` |
| `spawner::merge_spawn_child_path` | `src/tmux.rs`, two unit tests | `tddy_daemon_kernel_privilege`, its owner |
| `supervisor_client::SpawnBackendChoice::Supervisor` | `src/cli_session_manager/recorded_terminals_tests.rs` | a double of `UserTerminals` |

The other mentions are doc comments, `docs/module-layout.md`, and uses of `tddy_spawn_api` that stay.
No file under `tests/` names `tddy_spawn`.

### 2. The new port: `packages/tddy-spawn/api/user_terminals.rs`

```rust
/// A terminal to open as another OS user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserTerminalRequest {
    pub os_user: String,
    /// The program and its arguments, each passed verbatim.
    pub argv: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub working_dir: Option<PathBuf>,
    pub rows: u16,
    pub cols: u16,
}

/// A live terminal: its process, and the PTY master, which is the caller's to own.
#[derive(Debug)]
pub struct UserTerminal {
    pub pid: u32,
    pub master_fd: OwnedFd,
}

/// Opens terminals as OS users this process may not become. A terminal that cannot be opened is an
/// `Err` naming the cause, never one running as this process's own user instead.
#[async_trait]
pub trait UserTerminals: std::fmt::Debug + Send + Sync {
    /// The socket of the supervisor that opens them, or `None` on an unsupervised host.
    fn supervisor_socket(&self) -> Option<PathBuf>;
    async fn open(&self, request: UserTerminalRequest) -> anyhow::Result<UserTerminal>;
    /// Wait until the terminal's process has ended, and say how.
    async fn wait_for_exit(&self, pid: u32) -> TaskStatus;
    /// Ask for the terminal's process to be stopped.
    async fn stop(&self, pid: u32);
}
```

The module is `#[cfg(unix)]`. The fields are today's parameters of `spawn_pty_via_supervisor`:

```rust
pub async fn spawn_pty_via_supervisor(fs: &dyn Fs, supervisor_socket: &Path, os_user: &str,
    argv: &[String], env: BTreeMap<String, String>, working_dir: Option<PathBuf>,
    (rows, cols): (u16, u16)) -> anyhow::Result<SupervisedPtySpawn>
pub async fn wait_for_supervised_pty_exit(supervisor_socket: &Path, pid: u32) -> TaskStatus
pub async fn stop_supervised_pty(supervisor_socket: &Path, pid: u32)
```

**Implementation**, in `packages/tddy-spawn/src/supervisor_pty.rs`:

```rust
#[derive(Debug, Clone)]
pub struct SupervisorTerminals { backend: SpawnBackendChoice, fs: Arc<dyn Fs> }
impl SupervisorTerminals { pub fn new(backend: SpawnBackendChoice, fs: Arc<dyn Fs>) -> Self }
```

The three functions become private and it calls them. `SupervisedPtySpawn` goes, since nothing else
names it: the api's `UserTerminal` takes its place. With `ForkedWorker`, `supervisor_socket` is `None`,
`open` is an error, `wait_for_exit` is `TaskStatus::Failed`, and `stop` logs that there is no
supervisor. The manager asks none of the three of an unsupervised host.

### 3. One method on `UserProcesses`: `packages/tddy-spawn/api/user_processes.rs`

```rust
#[cfg(unix)]
fn run_output_as_user(&self, os_user: &str, program: &Path, args: &[String])
    -> Result<CaptureAsUser, UserRunRefused>;

/// Why a run did not get as far as starting its program.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UserRunRefused {
    /// This process may not become the user. The text is complete in itself.
    CannotBecomeUser(String),
    /// The run could not be prepared.
    NotPrepared(String),
}
```

- `CaptureAsUser { resolved_program: PathBuf, result: std::io::Result<Output> }` moves to the api from
  `src/spawn_as_user.rs`, unchanged. The re-export in `spawner.rs` goes.
- `BackendUserRunner` delegates to `spawn_as_user::run_output_as_user`. A `CannotBecomeUser` found by
  `downcast_ref` becomes the first variant, every other error the second, each as `to_string()`.
- `tddy-host-service`'s four implementations gain the method: `src/no_user_processes.rs`,
  `src/test_user_processes.rs`, the double in `src/host_tooling.rs` and `tests/brokered_agent_probe.rs`.

### 4. `tddy-cli-sessions`

```rust
// tmux.rs
static USER_RUNNER: OnceLock<Arc<dyn UserProcesses>>;
pub fn set_user_runner(runner: Arc<dyn UserProcesses>)          // the first call wins, as today
pub fn list_tmux_sessions_with_runner(os_user: &str, runner: &dyn UserProcesses)
    -> Result<Vec<TmuxSession>, Status>
// cli_session_manager.rs, in place of set_spawn_backend
pub fn set_user_terminals(&self, terminals: Arc<dyn UserTerminals>)
```

- `run_tmux_as_user` resolves the tmux binary first, as today. Then: a supervised runner runs it with
  `run_blocking`, an unsupervised one with `run_output_as_user`, and no runner is a `TmuxError` saying
  that none was installed.
- The error texts stay: `CannotBecomeUser(text)` is `text` alone, `NotPrepared(text)` is
  `cannot run tmux as {os_user}: {text}`, and a program that did not start is
  `tmux ({resolved}) could not be run: {e}`.
- `list_tmux_sessions` (without a runner) goes: nothing calls it.
- `ensure_reachable_here` is unchanged. With no runner it decides as on an unsupervised host.
- `supervised_pty_backend_for` answers the port and its socket when there is a socket and `os_user` is
  not this process's user. A manager that was given no terminals spawns locally, as an unwired manager
  does today, and the kernel refuses another user there with `CannotBecomeUser`.
- `BUILD.bazel` and `Cargo.toml`: `//packages/tddy-spawn` goes. The Cargo entry stays only if the
  manifest needs it for the api, as `tddy-host-service` has it.

### 5. Where the implementations are handed in

| Port | Installed by | Today |
|---|---|---|
| `UserTerminals` | `tddy-daemon`, `src/runtime/mount_host.rs`, `build_connection_impl`: `shared_cli_manager.set_user_terminals(Arc::new(SupervisorTerminals::new(options.spawn_backend.clone(), ..)))` | `set_spawn_backend` on the same line |
| `UserProcesses` for tmux | `DaemonSessionHost::new` (`svc_host_builders.rs`), with the `user_runner` it already builds | `session_tmux` in `svc_terminal_ports.rs`, each time the terminal service is built |

- `svc_terminal_ports/tmux_host.rs` passes `&self.user_runner` in place of `Some(&runner)`.
- No other crate calls `set_spawn_backend`, `set_user_runner` or the listing.

### 6. Suites

No suite moves.

- **`tddy-cli-sessions`**: the five host-tools suites (`tmux_agent_end`, `tmux_clipboard`, `tmux_mouse`,
  `tmux_pane_start_and_kill`, `tmux_reattach`) run a real tmux with no session host, so each installs a
  double where it points `TMUX_TMPDIR` at its private server. The double is `tests/support/own_user_processes.rs`: it runs the
  program as the test's own user, with `HOME`, `PATH` (from `tddy_daemon_kernel_privilege`) and the
  working directory `spawn_as_user` gives, and refuses any other user.
- `recorded_terminals_tests.rs`: `a_manager_on_a_supervised_host` takes a double with a socket whose
  `open` refuses. Its two tests keep their assertions.
- New unit test in `tmux.rs`: with no runner given, a run is refused with the text that says so. The
  static is process-wide, so the runner is passed to an inner function and not read in the test.
- **`tddy-spawn`**, `tests/brokered_user_runner.rs`: `run_output_as_user` for this user, for a user this
  process cannot become, for an unknown user, and for a program that is not there. `SupervisorTerminals`
  unsupervised: `open` is an error.
- **`tddy-session-lifecycle`**: its tmux suites build a `DaemonSessionHost`, which installs the runner.
- **`tddy-agent-launch`**: no suite runs this host's tmux through these functions and asserts on the
  answer. Its tmux suites reach a target through a shell.
- `[G]` must build the test targets of `tddy-cli-sessions`, `tddy-spawn`, `tddy-host-service`,
  `tddy-agent-launch`, `tddy-session-lifecycle` and `tddy-daemon`, and must run the host-tools suites
  (`--config=host-tools`) of the first and the fifth: an uninstalled runner fails at run time, not at
  compile time.

### 7. Docs at the wrap

`packages/tddy-spawn/docs/spawning-as-another-user.md` (the port),
`packages/tddy-cli-sessions/docs/module-layout.md` (`CliSessionManager` and tmux paragraphs).

## Decisions

- **A terminal is its own port, not methods on `UserProcesses`.** A run ends with its output; a terminal
  hands over a descriptor and lives on. Rejected: one wide port, whose every double would have to answer both.
- **`SpawnBackendChoice` stays in `tddy-spawn`**, as n29 decided. Rejected: that enum as an api value,
  which would have every caller choose the backend again.
- **The port shows the supervisor's socket.** `PtyHandle::supervisor_socket` needs it, because
  `tddy-agent-launch` signals through it. Rejected: a `signal` method now, which would pull part of P30
  into this node.
- **`run_output_as_user` joins the port.** `start_output_as_user` reports a refusal, a failed
  preparation and a program that did not start as one text, and tmux's messages tell them apart.
  Rejected: parsing that text, or changing the messages.
- **`anyhow::Result` from `open`**, so the caller prints the same chain of causes as today. Six apis
  already use it.
- **The session host installs tmux's runner, once, when it is built.** Its suites build it without the
  daemon. The daemon reaches tmux only through a host, so nothing runs between. n82 moves the call to
  the wiring with the rest of P308. Rejected: a second install in `tddy-daemon`, which would make the
  first of two calls win.
- **No runner is an error for tmux; no terminals means an unsupervised manager.** The first replaces a
  direct run that `tddy-cli-sessions` can no longer make. The second is today's default, and it still
  refuses another user.
- **`SupervisorTerminals` is a type of its own**, beside the supervised PTY code. Rejected: a third
  implementation on `BackendUserRunner`, whose file also holds the remote-shell port.
- **Contract self-review:** the one deleted file is the row above. Every use of `tddy-spawn` in the
  crate, tests included, is in the table of step 1 with where it goes. The row does not cascade.
