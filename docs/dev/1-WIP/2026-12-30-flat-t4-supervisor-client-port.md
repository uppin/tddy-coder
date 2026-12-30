# flat-t4 SC: tddy-supervisor's client behind a port (#flat-t4 30)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- New `packages/tddy-supervisor/api` (`tddy_supervisor_api`): the spawn requests, the session and stream values, the error, the handover names, and two ports: `Supervisors` (reach one) and `SupervisorCalls` (ask it).
- `tddy-supervisor` implements the ports over its socket client. The protobuf messages and the `SCM_RIGHTS` receive stay inside it.
- `tddy-spawn` and `tddy-session-lifecycle` name the api only. `tddy-daemon` installs the implementation.

## Rows cut

P311 `tddy-session-lifecycle` -> `tddy-supervisor`, P345 `tddy-spawn` -> `tddy-supervisor`.

**Left out:** P65 `tddy-cli-sessions` -> `tddy-spawn`; its row file stays byte-identical (see Decisions).

## Boundaries

- Classes: `tddy-supervisor`, `tddy-spawn` and `tddy-session-lifecycle` are deep modules, `tddy-daemon` is wiring. An `:api` needs no row in `crates.json`. New part `tddy-spawn/whole/wiring-tests`, class `wiring_tests_only`.
- New edges: `tddy-spawn` and `tddy-session-lifecycle` -> `tddy-supervisor/api`; `tddy-spawn/whole/wiring-tests` -> `tddy-spawn`, `tddy-supervisor`. The api depends on no package of this repository.
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No new external crate: the api takes `serde`, `tokio` (its channel type, as `tddy-daemon-kernel/api` does) and `async-trait`, all in `tddy-supervisor`'s manifest.
- Size (`lines.py`, production): `tddy-supervisor` 6,240, `tddy-spawn` 4,728, `tddy-session-lifecycle` 19,710 (over the limit; this node changes paths there, so no treatment here).
- `Cargo.toml` of the two callers keeps `tddy-supervisor`: an api has its Bazel form alone. The comment says so, as in `tddy-zed-extensions`.

## Placement

**Streak:** `#flat-t4` — node 30
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/supervisor-client-port`
**Why standalone:** it needs no other node.

## Dependencies

No behaviour need on an open node. No open flat-t4 PR edits `tddy-spawn` or `tddy-supervisor`. Shared files:

| PR | Shared files | Order |
|---|---|---|
| #1594 (n31) | `tddy-daemon/src/runtime/build_context.rs`: both add an installer beside `install_host_relay` | the one real overlap; whoever lands second keeps both lines |
| #1582 | `tddy-session-lifecycle/{BUILD.bazel,Cargo.toml}`; root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock`; `crates.json` | **this node lands second**; neighbouring lines |
| #1583 | root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock`; `crates.json`. It edits `coding_agent_launcher/headless.rs`, this node its parent file | **this node lands second** |
| #1588, #1589 | root `BUILD.bazel`, `Cargo.lock` | **this node lands second** |
| #1592 (n27) | root manifests, `crates.json`; it plans edits in `tddy-session-lifecycle`, in other files | whoever lands second rebases |
| #1590, #1593, #1595 | none by their plans, beyond root manifests | whoever lands second rebases |
| #1564 (not flat-t4) | `tddy-spawn/tests/os_user_shell_through_a_supervisor.rs`, which this node moves | whoever lands second carries its `#[ignore]` and `assert!(is_root())` to the moved file |

Needed by: n62 (P65), n63 (P359), n77 (P30). n29 and n26 edit `tddy-spawn` later.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the two row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n62, n63, n77

## Plan

### 1. `tddy-supervisor/api`

`BUILD.bazel`: `tddy_rust_api(crate_name = "tddy_supervisor", crates = ["serde", "tokio"], proc_macro_crates = ["async-trait"])`. `has_api = True` on the crate; `"tddy-supervisor/api"` in the root `BUILD.bazel` package list.

| Module | Items, as they are today | From |
|---|---|---|
| `request` | `SpawnSessionRequest { os_user: String, tool_path: PathBuf, args: Vec<String>, env: BTreeMap<String, String>, working_dir: Option<PathBuf>, scope: Option<String> }`; `SpawnRelayedRequest`: the same six and `relay_socket: PathBuf, stderr_socket: Option<PathBuf>`; `SpawnPtyRequest`: the same six and `pty_socket: PathBuf, rows: u16, cols: u16`; `SpawnedProcess { pid: u32 }`; `enum SessionState { Running, Exited }`; `SessionStatus { pid: u32, state: SessionState, exit_code: Option<i32> }`. Derives and `#[serde(default)]` unchanged | `src/request.rs` |
| `streamed` | new values, below | replace the wire types at the client's surface |
| `error` | `enum SupervisorError { Denied, NotFound { name: String }, Invalid { message: String }, Unavailable { message: String }, OperationFailed { message: String } }` with `Display` and `Error` | `src/error.rs`; `ConfigError` stays |
| `handover` | `pub const SUPERVISOR_SOCKET_ENV: &str`, `pub const USERS_FILE_ENV: &str` | `src/spawn_broker.rs` |
| `handover` | `pub const SERVICE_SOCKET_FD_NAME: &str`, `pub const USER_SOCKET_FD_NAME_PREFIX: &str`, `pub fn user_socket_fd_name(os_user: &str) -> String` | `src/socket.rs` |
| `calls` | the two ports, below | new |

```rust
/// Spawn a binary as another OS user, its stderr streamed line by line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnStreamedRequest {
    pub os_user: String,
    pub tool_path: PathBuf,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub working_dir: Option<PathBuf>,
    pub scope: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamedEvent {
    Started { pid: u32 },
    Line { line: String },
    Exited(StreamedExit),
}

/// `code` is `None` when a signal ended the child.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamedExit {
    pub code: Option<i32>,
    pub stderr_tail: String,
}

pub type StreamedEvents = tokio::sync::mpsc::Receiver<Result<StreamedEvent, SupervisorError>>;

/// Reaches supervisors. No retry and no fallback: a supervisor that is not there is an error.
#[async_trait]
pub trait Supervisors: Send + Sync {
    async fn connect(&self, socket_path: &Path) -> Result<Box<dyn SupervisorCalls>, SupervisorError>;
}

/// One connection to a supervisor.
#[async_trait]
pub trait SupervisorCalls: std::fmt::Debug + Send + Sync {
    async fn spawn_session(&self, request: SpawnSessionRequest) -> Result<SpawnedProcess, SupervisorError>;
    async fn spawn_relayed(&self, request: SpawnRelayedRequest) -> Result<SpawnedProcess, SupervisorError>;
    async fn spawn_pty(&self, request: SpawnPtyRequest) -> Result<SpawnedProcess, SupervisorError>;
    async fn spawn_streamed(&self, request: SpawnStreamedRequest) -> Result<StreamedEvents, SupervisorError>;
    async fn session_status(&self, pid: u32) -> Result<SessionStatus, SupervisorError>;
    async fn stop_session(&self, pid: u32) -> Result<SessionStatus, SupervisorError>;
    async fn signal_session(&self, pid: u32, signal: i32) -> Result<SessionStatus, SupervisorError>;
    /// Take the PTY master the supervisor sent over `handover`, the accepted connection to `pty_socket`.
    fn receive_pty_master(&self, handover: &std::os::unix::net::UnixStream) -> std::io::Result<OwnedFd>;
}
```

The seven calls have the signatures of `SupervisorClient`'s methods, except `spawn_streamed`, which today takes `wire::SpawnStreamedRequest` and yields `wire::StreamedEvent`. The services, scopes and sandbox calls have no caller outside the crate and stay off the port.

### 2. `tddy-supervisor`

- `src/request.rs`, `error.rs`, `socket.rs`, `spawn_broker.rs` import the moved names from the api for the crate's own code (`pub(crate) use`). `lib.rs` re-exports none of them: no compatibility re-export, so the crate's suites import from `tddy_supervisor_api`. `tddy-e2e/install-config` names none of them.
- New `src/socket_supervisors.rs`: `pub struct SocketSupervisors;` implements `Supervisors` with `SupervisorClient::connect`; `impl SupervisorCalls for SupervisorClient` delegates to the inherent methods, and `receive_pty_master` calls `pty_broker::recv_fd_over_socket`.
- `src/protocol.rs` gains `spawn_streamed_to_wire(SpawnStreamedRequest) -> Result<wire::SpawnStreamedRequest, SupervisorError>` (through `path_to_wire`, like its siblings) and `streamed_event_from_wire(wire::StreamedEvent) -> Option<StreamedEvent>`.
- `src/client.rs`: `spawn_streamed` takes and yields the api values. An event whose `oneof` is unset is not forwarded; `follow_clone_events` ignores it today. It still counts as the supervisor being alive for the progress deadline.
- Server side (`server.rs`, `server/rpc.rs`, `streamed.rs`) keeps the wire types.
- Tests: `supervisor_streamed_spawn.rs` and `supervisor_call_deadline.rs` ask with and read the api values (the fake peer in the second keeps encoding wire frames). `supervisor_names_no_coding_agent.rs` scans `api/` beside `src/`. New unit tests for the two conversions, the unset event included.

### 3. Every use the two callers make

**P345 `tddy-spawn`**

| Use | Goes to |
|---|---|
| `supervisor_client.rs` `SUPERVISOR_SOCKET_ENV` | `api::handover` |
| `supervisor_client.rs` `SupervisorClient::connect`, in `connect_supervisor` | `Supervisors::connect` on the installed port. `connect_supervisor(socket_path: &Path) -> anyhow::Result<Box<dyn SupervisorCalls>>`; its context "could not reach tddy-supervisor at <path>" stays |
| `supervisor_client.rs` `SessionState`, four uses; `signal_session`, `stop_session` | `api::request`; `SupervisorCalls` |
| `supervisor_pty.rs` `SessionState`, `SpawnPtyRequest` | `api::request` |
| `supervisor_pty.rs` `SupervisorClient::connect`, three calls | `connect_supervisor` |
| `supervisor_pty.rs` `pty_broker::recv_fd_over_socket` | `SupervisorCalls::receive_pty_master` |
| `supervisor_pty.rs` `spawn_pty`, `session_status`, `stop_session` | `SupervisorCalls` |
| `os_user_shell.rs` `SessionState`, `SpawnRelayedRequest` | `api::request` |
| `os_user_shell.rs` `SupervisorClient` in `relayed_exit` and `RelayedChild` | `&dyn SupervisorCalls`; `Box<dyn SupervisorCalls>` |
| `os_user_shell.rs` `spawn_relayed`, `session_status`, `stop_session` | `SupervisorCalls` |
| `child_exit.rs` `SessionState`, `SessionStatus` (code and tests); `session_status` | `api::request`; `SupervisorCalls` |
| `supervisor_spawn.rs` `SessionState`, `SpawnSessionRequest`, `SupervisorError` | `api::request`, `api::error` |
| `supervisor_spawn.rs` `SupervisorClient` in `watch_session_startup` | `&dyn SupervisorCalls` |
| `supervisor_spawn.rs` `proto::…::{SpawnStreamedRequest, StreamedEvent, StreamedExited, streamed_event::Event}`, and `{StreamedLine, StreamedStarted}` in its tests | `api::streamed` |
| `supervisor_spawn.rs` `spawn_session`, `spawn_streamed`, `session_status`, `stop_session` | `SupervisorCalls` |
| `tests/supervised_clone_plan.rs` `policy::{resolve_spawn_env, SpawnKind}` | that one test moves (§ 4) |
| `tests/os_user_shell_through_a_supervisor.rs` `install_stdio_framing`, `run_on` | the suite moves (§ 4) |

Injection: a process slot, new `src/supervisors_slot.rs`, in the shape of `tddy-daemon-sandbox`'s `host_relay_slot.rs`: `install_supervisors(Arc<dyn Supervisors>) -> Result<(), SupervisorsAlreadyInstalled>` and `supervisors() -> Result<Arc<dyn Supervisors>, NoSupervisors>`. A process that skipped it fails each supervised operation with an error naming the socket and the missing install, and never spawns locally. Installer: `tddy-daemon/src/runtime/build_context.rs:151`, directly after `tddy_supervisor::install_stdio_framing`, which every client connection already needs there. `tddy-desktop` builds the same context.

**P311 `tddy-session-lifecycle`** (values only)

| Use | Goes to |
|---|---|
| `src/coding_agent_relay.rs` `SpawnRelayedRequest`, `SpawnedProcess`, `SupervisorError` (code and tests) | `api::request`, `api::error` |
| `src/coding_agent_relay.rs` `SupervisorRelay`, `client.spawn_relayed(request)` | unchanged: `connect_supervisor` now returns the port |
| `src/coding_agent_launcher.rs`, five test uses of the same three types | `api::request`, `api::error` |
| `src/connection_service/user_socket_tests.rs` `SERVICE_SOCKET_FD_NAME`, `user_socket_fd_name` (twice), `USER_SOCKET_FD_NAME_PREFIX`, `spawn_broker::USERS_FILE_ENV` | `api::handover` |
| `tests/supervisor_spawn_delegation.rs` `request::SpawnSessionRequest` | `api::request` |

No other crate changes. `tddy-agent-launch/src/tool_process_tab.rs` calls `connect_supervisor(…).await?.stop_session(…)` and `.signal_session(…)`, which compile as they are on the boxed port.

### 4. Tests that need the real supervisor

New `packages/tddy-spawn/whole/wiring-tests` (`BUILD.bazel`, `Cargo.toml`, `README.md`, `tests/`; root `Cargo.toml` members, root `BUILD.bazel` package list and cargo files, `crates.json`). Each test installs `SocketSupervisors` first.

| Moves there | From |
|---|---|
| `os_user_shell_through_a_supervisor.rs`, whole; `tddy-spawn`'s `tddy-stdio-testing` dev-dep goes with it | `tddy-spawn/tests` |
| `an_ssh_clone_needs_no_supervisor_env_configuration`, with a copy of its `an_ssh_clone_env` helper | `tests/supervised_clone_plan.rs`; the other four stay and compare `tool_path` as a `Path` |
| `fails_to_reach_a_declared_supervisor_whose_socket_is_absent`, so a missing socket is still dialled for real | `tests/supervisor_routing.rs`; the other four stay |

Two tests in `tests/os_user_shell.rs` and one in `tests/brokered_user_runner.rs` stay and install an in-file double of `Supervisors` that answers `Unavailable` naming the path it was given.

The unreachable-supervisor tests of other crates need no edit. They assert that the operation fails naming the socket, or only that it fails, and that nothing was spawned: `tddy-session-lifecycle/tests/supervisor_spawn_delegation.rs`, `tddy-daemon-rpc/tests/{supervisor_clone_delegation,create_project_acceptance}.rs`, `tddy-cli-sessions` `recorded_terminals_tests.rs`, `tddy-host-service` `host_tooling.rs`. They now fail at the missing install instead of the dial.

New in `tddy-spawn`: a test that `connect_supervisor` with nothing installed names both the socket and the missing install.

### 5. Gates

Guard; `-Dwarnings` builds and tests of `tddy-supervisor` and its api, `tddy-spawn` and its `whole/wiring-tests`; `tddy-session-lifecycle` (`-unit` and `supervisor_spawn_delegation`); the four other suites of § 4; builds of `tddy-agent-launch`, `tddy-daemon` and `tddy-e2e/install-config`. The supervisor's real-binary suites need `--config=host-root`.

## Decisions

- **The prost decoding is hidden in the adapter; there is no proto contract part.** `src/protocol.rs` already converts every other message, and says that callers never see the wire form. `SpawnStreamed` was the one leak. A proto part would be a second crate with a `build.rs`, would tie `tddy-spawn` to the wire, and would keep prost in its build. Cost: two conversions and three small types.
- **fd passing is hidden in the adapter too, as `receive_pty_master` on the port.** `recv_fd_over_socket` is an unsafe `recvmsg`, so it is I/O and fits neither an api nor a library. Its other half, `send_fd_over_socket`, stays beside it. Rejected: a copy in `tddy-spawn`, which would be a second unsafe implementation; and moving the whole handover into the supervisor, which would take `tddy-spawn`'s filesystem port and socket directory along.
- **The implementation arrives by a process slot, not a parameter.** `connect_supervisor` is reached through `OsUserShell`, `BackendUserRunner`, `CloneHandle` and free functions, used in eight other crates. A parameter would edit them all, and n29, n62, n63 and n77 are about to replace those call sites. The framing that the same connection needs already arrives by slot, on the line above.
- **P65 is left out.** The node map gives the row to n62. Beside the PTY functions, `tddy-cli-sessions` uses `SpawnBackendChoice`, `BackendUserRunner`, `UserRunOutput`, `merge_spawn_child_path` and `run_output_as_user`, which are n29's. This node does the supervised-PTY part's groundwork: `supervisor_pty.rs` no longer needs the supervisor's implementation. Follow-up: **n62 cli-sessions-spawn** gives `spawn_pty_via_supervisor`, `wait_for_supervised_pty_exit` and `stop_supervised_pty` a port in n29's `tddy-spawn/api`.
- **`user_socket_fd_name` goes into the api although it is a function.** It is the spelling of a protocol name, and the test that pins the daemon's copy of it needs it.
- **`StreamedExit` has no `signal`.** The proto field is reserved, the server always leaves it unset, and nobody reads it.
- **A tool path that is not UTF-8 is refused.** `SpawnStreamedRequest.tool_path` is a `PathBuf` like its siblings, so `path_to_wire` refuses what `display()` replaced silently. No other behaviour changes.
- **Contract self-review:** the two deleted files are the two rows of `Rows cut`, and P65's is untouched. The use tables come from a grep of `tddy_supervisor` over both callers' `src` and `tests`; every hit that is not a comment is in one. The guard result is in the PR.

## Risks

- A process that reaches a supervisor without building `tddy-daemon`'s runtime context gets `NoSupervisors`. None exists today: such a process would already fail on the missing framing.
- The port's futures must stay `Send`: `watch_supervised_exit` awaits them in `tokio::spawn`.
- `os_user_shell_through_a_supervisor` returns early unless it runs as root, so a green run proves nothing there until #1564 lands.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
