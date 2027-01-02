# flat-t4 n71: a split session is given its main terminals (#flat-t4 71)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-cli-sessions` gets an interface, `tddy-cli-sessions/api`: the port a main terminal is spawned and recorded through, a handle port, and the exit hook.
- `CliSessionManager` and `PtyHandle` implement the ports. Nothing in them changes otherwise.
- `tddy-session-split` names the interface only, its tests included.
- The wired daemon behaves as before: the same argv, environment, recording, startup watch, messages and statuses.

## Rows cut

| Row | From | To |
|---|---|---|
| P317 | `tddy-session-split` | `tddy-cli-sessions` |

**P282** (`tddy-session-lifecycle` → `tddy-cli-sessions`) stays. It is a cascade of its own: see _What is left of node 71_.

## What `tddy-cli-sessions` already takes as ports

Both nodes before this one have landed; neither gave the crate an interface of its own.

- n62: `UserProcesses` and `UserTerminals` (`tddy-spawn/api`), through `tmux::set_user_runner` and `set_user_terminals`.
- n46b (#1687): `PtySpawner` (`tddy-pty/contract`), through `set_pty_spawner`; `tddy-pty/testing` has a test's spawner.
- `Tasks` (`tddy-task/contract`), through `with_tasks`.

## Every use in `tddy-session-split`, on `bb994a304`

| Place | Uses | Becomes |
|---|---|---|
| `src/split_ports.rs:43`, `:140` | `cli_manager: Arc<CliSessionManager>` | `main_terminals: Arc<dyn MainTerminals>` |
| `src/split_ports.rs:94-95` | `ExitHook` in `SplitSessionPointers::place` | the interface's `ExitHook` |
| `src/svc_spawn_split_agent/split_agent_pty.rs:14`, `:21`, `:25`, `:37` | `ExitHook`, the manager, `PtyHandle`, `spawn_rendered_main` | `&dyn MainTerminals`, `Arc<dyn SessionTerminal>`, `spawn_main` |
| `src/svc_spawn_split_agent/launch.rs:35`, `:123`, `:141` | `PtyHandle`, the manager | the same two ports |
| `src/svc_spawn_split_agent/launch.rs:254-266` `split_argv_with_flags` | `CliSessionManager::with_launch_flags` | deleted; `RenderedMain` carries the prompt and the flags |
| `src/svc_spawn_split_agent.rs:251-270` | `PtyHandle`, `main_capture_recording_path`, `record_main_capture` twice | `record_main` twice |
| `src/svc_spawn_split_agent.rs:500`, `src/svc_split_agent_metadata.rs:18` | `handle.pid` | `handle.pid()` |
| `src/svc_spawn_split_agent/startup.rs:7`, `:112-128` | `pty_done`, `capture`, `task_status()` | `ended()`, `capture()`, `task_status()` |
| `src/svc_spawn_split_agent/split_agent_pty_tests.rs` | a real manager | a double, § 4 |
| `tests/split_room_hosting_port.rs:14`, `:350`, `:1001` | a real manager, `ExitHook` | a double, § 4 |

`whole/wiring-tests` names nothing of the crate.

## Boundaries

- One new target, `//packages/tddy-cli-sessions/api:api`. No new package or part, no `crates.json` row, no external crate new to the workspace, no allowlist row added, no stub.
- Edge lost: P317. Edges gained: `tddy-session-split`, `tddy-agent-launch` and `tddy-cli-sessions` to the interface.
- `tddy-agent-launch` keeps P8 and `tddy-session-lifecycle` keeps P282. Both go on naming the implementation.
- Not touched: tmux, control leases, tabs, rosters, re-attach, managed workflows, `tddy-pty`, `tddy-task`.

## Placement

**Streak:** `#flat-t4`, node 71, first of its PRs
**Unit:** standalone, one PR
**Base:** `master` (`bb994a304`)
**Branch:** `feature/flat-t4/cli-sessions-api`

## Dependencies

Needs n62 and n46b, which are on `master`. It waits for no open PR.

No open PR of the streak edits `tddy-session-split`, `tddy-cli-sessions` or `tddy-session-driver`. What is shared:

| PR | Overlap |
|---|---|
| #1728 (n45b) | root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock` only, of which this PR edits `Cargo.lock` |
| #1732 (n85a) | `handler_state.rs`, `tddy-agent-launch/BUILD.bazel`, `Cargo.lock` |
| #1733 (n24d) | `handler_state.rs`, `Cargo.lock` |
| #1738 (n85b) | as #1732, whose commits it carries |
| #1739 (n24e), #1740 (n75b) | `handler_state.rs`, `tddy-agent-launch/BUILD.bazel`, `bazel/acceptance/agent-launch.txt`, `Cargo.lock` |

In `handler_state.rs` this PR changes one line, in `split_sessions()` (`:347`). In `tddy-agent-launch/BUILD.bazel` it adds one. In `tddy-session-lifecycle` it touches no manifest. Any order;
whoever lands second rebases, and regenerates `Cargo.lock` with `//:crates_repin`.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P317.json` is deleted.
- [x] `//tools/flat-dependencies:all`: `guard_test` fails on exactly this edge.
- No stubs are pushed.

## Plan

### 1. The interface, `packages/tddy-cli-sessions/api`

`BUILD.bazel`: `tddy_rust_api(crate_name = "tddy_cli_sessions", crates = ["anyhow", "tokio"], proc_macro_crates = ["async-trait"], deps = [tddy-task/api, tddy-task/terminal])`. `lib.rs` and `mod.rs` in the
usual shape. The crate gets `has_api = True` and `pub use tddy_cli_sessions_api::api;`.

`exit_hook.rs`, the alias of `cli_session_manager/pty_spawn.rs:34` unchanged:

```rust
pub type ExitHook = Box<
    dyn FnOnce(
            Arc<std::sync::Mutex<tddy_task_terminal::TerminalCapture>>,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>
        + Send,
>;
```

`session_terminal.rs`:

```rust
/// A running terminal of a session, as its starter watches it.
pub trait SessionTerminal: Send + Sync {
    /// The PID of the spawned process.
    fn pid(&self) -> u32;
    /// Becomes `true`, and its sender drops, once the terminal has ended.
    fn ended(&self) -> watch::Receiver<bool>;
    /// How the process ended, once it has.
    fn task_status(&self) -> TaskStatus;
    /// The rolling capture of what the terminal printed.
    fn capture(&self) -> Arc<std::sync::Mutex<TerminalCapture>>;
}
```

`main_terminals.rs`:

```rust
/// A session's main terminal, its argv already rendered by the launcher that owns the template.
pub struct RenderedMain {
    pub session_type: String,
    pub worktree_path: PathBuf,
    pub model: String,
    pub argv: Vec<String>,
    /// The prompt `argv` ends with, when it carries one: `flags` go before it.
    pub prompt: Option<String>,
    pub flags: Vec<String>,
    /// The agent's whole environment.
    pub env: Vec<(String, String)>,
    /// The session's owner, or `None` to run as the daemon.
    pub os_user: Option<String>,
    pub on_exit: Option<ExitHook>,
}

/// What spawns and records the main terminals of sessions.
#[async_trait]
pub trait MainTerminals: Send + Sync {
    async fn spawn_main(
        &self,
        session_id: &str,
        main: RenderedMain,
    ) -> anyhow::Result<Arc<dyn SessionTerminal>>;

    /// Record the running main of `session_id` where a stopped session's history is read from,
    /// under `tddy_data_dir`. Recording again replaces the earlier registration.
    async fn record_main(&self, session_id: &str, tddy_data_dir: &Path);
}
```

### 2. The implementation

A new `src/cli_session_manager/main_terminals.rs`:

- `impl MainTerminals for CliSessionManager`. `spawn_main` applies `with_launch_flags(argv, prompt, None, &flags)` and calls `spawn_rendered_main`. `record_main` calls `record_main_capture` with
  `main_capture_recording_path(tddy_data_dir, session_id)`.
- `impl SessionTerminal for PtyHandle`, over its public fields.

`spawn_rendered_main`, `record_main_capture`, `with_launch_flags`, `main_capture_recording_path` and `PtyHandle` keep their signatures: agent launch, the session host and the driver call them.

`ExitHook` leaves `pty_spawn.rs`, and `pub use pty_spawn::ExitHook` goes. Its importers take it from the interface, by path only:

- `tddy-cli-sessions`: `pty_spawn.rs`, `launch.rs`, `tmux_exit_hook.rs`, `whole/wiring-tests/tests/exit_hook.rs`;
- `tddy-agent-launch/src`: `agent_token_renewal.rs` and its tests (`:255`, `:277`), `cli_harness_tmux.rs`, `cli_resume_token.rs`, `cli_session_pointer.rs` and its tests (`:206`),
  `opencode_cli_spawn/{harness_followers, harness_launch}.rs`, `remote_agent_launch.rs`, `spec_launch.rs`, `split_session_pointers.rs` and its tests;
- `tddy-session-driver/src/session.rs:18`, a wiring node, as `tddy_cli_sessions::api::ExitHook`.

### 3. The split topic and its host

- `tddy-session-split`: the table above. `SplitAgentPty` gains `prompt` and `flags`; `launch.rs` fills them with `Some(initial_prompt.trim())` when it is not empty, and `extra_args`.
- `BUILD.bazel:6` becomes `//packages/tddy-cli-sessions/api:api`. `Cargo.toml` keeps `tddy-cli-sessions` with the usual comment, as the interface has no Cargo package. `tddy-pty-testing` leaves both
  manifests: no test of the crate opens a PTY any more. That changes `Cargo.lock`.
- `tddy-session-lifecycle/src/connection_service/handler_state.rs:347`: `main_terminals: self.cli_manager.clone()`. The coercion names no type, so the host needs no edge to the interface yet.
- `tddy-agent-launch/BUILD.bazel` gains the interface. `bazel/acceptance/agent-launch.txt` gains `build //packages/tddy-cli-sessions/api:api`.

### 4. Tests

No file moves, and no test is renamed or lost.

| Suite | Tests | Now |
|---|---|---|
| `tddy-session-split/src/.../split_agent_pty_tests.rs` | 2 | on a double that keeps each `RenderedMain`; they assert the environment handed to the port |
| `tddy-session-split/tests/split_room_hosting_port.rs` | 5 | `NoMainTerminals`, which fails the test by name through `not_reached_before_the_room`: these starts stop at the room |
| `tddy-session-split/src/.../startup.rs` | 5 | unchanged: they watch a channel and text |

The stub agent of `split_agent_pty_tests.rs` read its real environment. That the child sees only what it is given is kept one crate down, by
`an_agent_main_spawned_through_spawn_rendered_main_sees_no_unlisted_daemon_variable` in `tddy-cli-sessions/whole/wiring-tests`.

New, in `tddy-cli-sessions/whole/wiring-tests/tests/main_terminals_port.rs`, on the real pump and through `Arc<dyn MainTerminals>`:

- `a_main_spawned_through_the_port_runs_with_only_the_environment_it_is_given`
- `a_main_spawned_through_the_port_gets_its_flags_before_its_prompt`
- `a_main_recorded_through_the_port_is_written_where_its_history_is_read_from`
- `a_main_that_exited_reports_its_end_its_status_and_its_last_output`

Run by the builder: `:all` of `tddy-cli-sessions`, its wiring part, `tddy-session-split`, its wiring part, `tddy-agent-launch` and `tddy-session-driver`, and `//tools/flat-dependencies:all`. CI runs the
session host's and the daemon's.

## What is left of node 71

**P282** is 5/5 as one PR. Three things make it a cascade:

- **The manager goes on into agent launch.** The host hands its `Arc<CliSessionManager>` to `LaunchSessions` (`handler_state.rs:387`) and calls free functions there that take `&CliSessionManager`. With
  a port in the host, those signatures take the port too, though P8 stays.
- **The host re-exports the crate** (`lib.rs:41`, `:108`, `claude_cli_session.rs`, `session_dir_recorded_history.rs:15`). `tddy-daemon-rpc` and its tests, `tddy-daemon` and other crates' wiring suites reach the
  manager through that.
- **Its own tests build a real manager.** With the production edge cut, no row permits the edge for tests. `src/` has ten unit-test modules and two `test_util` files that call `CliSessionManager::new`.
  After #1728, which moves 36 suites to wiring parts, 38 files under `tests/` still name it.

Proposed, in this order:

| Node | What | Row | Needs | Size |
|---|---|---|---|---|
| 71b cli-sessions-terminals-port | `SessionTerminal` grows to what the host's terminal adapter uses; a port for the rest of the manager (terminals, leases, ends and starts, process tabs, rosters, re-attach); agent launch's functions take it. Values (`AgentEnd`, `AgentStart`, `ReattachOutcome`, `ReattachSkip`, `ProcessTab`, `MAIN_TERMINAL_ID`) go to the interface | none | 71; #1732, #1739, #1740 landed | 4/5 |
| 71c cli-sessions-tmux-port | the host's tmux calls: `tmux_session_alive`, `tmux_session_lives`, `list_tmux_sessions_with_runner` and the rest behind a port; `set_user_runner` and `set_pty_spawner` to the daemon's wiring; the name functions and `process_start` to a library part | none | 71b | 3/5 |
| 71d host-takes-its-terminals | the host takes the port; re-exports go and callers import from the owner; suites that start terminals move to the wiring parts, the others get an in-memory double | P282 | 71b, 71c, #1728, #1733 | 4/5 |

71b decides the shape of the manager's port: one trait, or one per topic. P8 (node 77) is easier after 71b and 71c, as the signatures are then done.

## Decisions

Taken by the planning agent, 2027-01-02.

1. **P317 alone; P282 is split off.** P317 is about 25 files with one seam. P282 reaches agent launch, the RPC crate, the daemon and over 100 test files.
2. **Two small ports, not one for the whole manager.** The split topic calls two of the manager's some fifty methods. 71b designs the rest from its callers.
3. **A handle port, not `PtyHandle` in the interface.** The handle holds the PTY's master and resizes it, which is behaviour. Alternative: a library part, as `tddy-task/handle`; it needs the PTY contract,
   and a library may hold no state between calls.
4. **The interface holds neither the recording's path nor the flag splicing.** Both are rules of the module. `record_main` and `RenderedMain::{prompt, flags}` keep them behind the port.
5. **`ExitHook` moves and is not re-exported at its old path.** The streak allows no compatibility re-export. It costs 12 files of agent launch one line each.
6. **The two PTY unit tests keep their names and get a double.** Alternative: move them to the wiring part, which would make `spawn_split_agent_pty` public. The child's side is asserted in
   `tddy-cli-sessions` already, and again through the port.
7. **Self-review of the contract against this changeset:** the one deleted row is the one the plan cuts.

## Green wave

Now. It can be built beside #1738, #1739 and #1740.
