# flat-t4 n46b: CLI sessions are given what opens their terminals (#flat-t4 46b)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `CliSessionManager` spawns and adopts PTYs through the `PtySpawner` port. It stops naming `tddy_pty::PtyRuntime`.
- The port gains `adopt_with_exit_hook`. Its trait and values move to a contract part, `tddy-pty/contract`, so that a library for tests can
  implement it.
- A library for tests, `tddy-pty/testing`, runs a test's program on a real pseudo-terminal.
- A manager with no spawner installed refuses a spawn by name. The daemon behaves as before, and no RPC changes.

## Rows cut

| Row | From | To |
|---|---|---|
| P434 | `tddy-cli-sessions` | `tddy-pty` |

## What the map said, checked on `a63356a37`

| Claim | Found |
|---|---|
| P421 is cut | Yes, by #1601 |
| The `PtySpawner` port exists | Yes, `tddy-pty/api/spawner.rs`, with `spawn_with_exit_hook` only |
| Add adopt | Needed: `pty_spawn.rs` calls `PtyRuntime::adopt_with_exit_hook` for a supervised cross-user terminal |
| Move `TERMINAL_VARIABLES` | Done by #1601. This crate never named it |
| Size S | No. Production is small; the tests are the work. #1601 and #1548 both left the row for that reason |

Every use of `tddy_pty` in the crate (`src/` only; no file under `tests/` names it):

| File | Names | Comes from |
|---|---|---|
| `cli_session_manager.rs` | `PtyRegistry` | `:api` |
| `cli_session_manager/launch.rs` | `ExitCodeInOutput`, `PtyEnvBase` | `:api` |
| `cli_session_manager/pty_handle.rs` | `strip_resize` | `tddy-pty/terminal`, a library |
| the same | `DEFAULT_TERM_ROWS`, `DEFAULT_TERM_COLS`, `PtyReady` | `:api` |
| `cli_session_manager/pty_spawn.rs` | `PtyReady`, `PtyEnvBase`, `ExitCodeInOutput`, `PtyExitHook`, the two sizes | `:api` |
| the same | `AdoptedPtySpec`, `PtyRuntime::adopt_with_exit_hook` | **the implementation** |
| `cli_session_manager/tmux_terminal.rs`, `tmux_location.rs` | `PtyEnvBase`; `ExitCodeInOutput` | `:api` |
| `pty_runtime.rs` | `PtyReady`, `PtyRegistry`, `PtyEnvBase`, `ExitCodeInOutput`, `PtyExitHook`, `PtySpawnSpec` | `:api` |
| the same | `PtyRuntime::spawn_with_exit_hook` | **the implementation** |

So three names keep the edge: two functions and one struct.

## Boundaries

- New parts of `tddy-pty`:
  - `contract/`, crate `tddy-pty-contract`, class `contract`. Depends on `tddy-task/contract`, `tddy-task/handle`, `tddy-task/terminal`.
  - `testing/`, crate `tddy-pty-testing`, class `library_for_tests`, `testonly`. Depends on `contract`, `tddy-pty/terminal`, `tddy-task/contract`,
    `tddy-task/handle`.
- New part `tddy-cli-sessions/whole/wiring-tests`, class `wiring_tests_only`.
- Edges gained:
  - `tddy-cli-sessions`: `tddy-pty/api`, `tddy-pty/terminal`. `tddy-session-lifecycle/contract` (from #1686): `tddy-pty/contract`.
  - Tests of `tddy-cli-sessions`, `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-session-split`, and `tddy-session-lifecycle/testing`:
    `tddy-pty/testing`.
  - The programs `tddy-daemon` and `tddy-session-driver`: `tddy-pty`.
- No external crate new to the workspace, no allowlist row, no stub.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`.
- Size (production / tests): `tddy-cli-sessions` 5,246 / 3,838, about +30 / -500. `tddy-pty` 684 / 471 and `:api` 170 / 50: most of the api
  moves to `contract`. No target goes over the limit.

## Placement

**Streak:** `#flat-t4`, node 46b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/cli-sessions-pty`

## Dependencies

**It starts after #1686 (n39b) lands.** That PR gives `DaemonSessionHost::new` one `HostAssembly` value with one test fixture. A field added to it
reaches every suite that builds a session host and changes none of their call sites. Without it, about 90 more test files change here.

| PR | Shared files |
|---|---|
| #1686 (n39b) | `svc_host_builders.rs`, `mount_host.rs`, `tddy-session-lifecycle/contract` and `/testing`, which it creates, and about 20 test files of `tddy-session-lifecycle` |
| #1670 (n67), being built | Root `BUILD.bazel`, root `Cargo.toml`, `Cargo.lock`, `tools/flat-dependencies/crates.json`, `tddy-session-lifecycle/BUILD.bazel` and `Cargo.toml`, `svc_host_builders.rs`, `mount_host.rs`. It moves `tddy-daemon-rpc/tests/coding_subagent_acceptance.rs`, which builds a manager and needs no edit here. No file of `tddy-cli-sessions`, `tddy-pty` or `tddy-agent-launch` |
| #1684 (engine, `api/` as a destination) | None. This node moves code **out of** an `api/`, which that PR does not claim |

n71 (`tddy-cli-sessions/api`) is not needed first. #1601 put this row after it; `tddy-pty/testing` removes that need.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P434.json` is deleted.
- [x] `//tools/flat-dependencies:all` on commit 2: `guard_test` fails on exactly that edge.
- No stubs are pushed.

## Green wave

After #1686. One lane, one builder: steps 1 to 4, then the test files, which the run names (a missed one fails with the refusal of step 3).

## Plan

### 1. The contract

Moved, unchanged but for `tddy_task_api::api::` paths, from `packages/tddy-pty/api/` to `packages/tddy-pty/contract/src/`:
`exit_status.rs` with its unit tests, `registry.rs`, `spawn.rs`, `spawner.rs`, `terminal_variables.rs`. `AdoptedPtySpec` joins them from
`src/adopted.rs`; `AdoptedPtyMaster` stays. `api/mod.rs` re-exports the contract's names, as `tddy-task/api` does, so no caller changes a path.

Signatures, from the code:

```rust
#[cfg(unix)]
pub struct AdoptedPtySpec {
    pub session_id: String,
    pub terminal_id: String,
    pub kind: String,
    pub pid: u32,
    pub master_fd: OwnedFd,
    pub initial_size: PtySize,
    pub exit_future: Pin<Box<dyn Future<Output = TaskStatus> + Send>>,
    pub stop_hook: Box<dyn FnOnce() -> Pin<Box<dyn Future<Output = ()> + Send>> + Send>,
}

#[async_trait]
pub trait PtySpawner: Send + Sync {
    async fn spawn_with_exit_hook(/* unchanged */) -> Arc<TaskHandle>;

    /// Adopt a PTY another process opened into the same task source, registry and pump.
    #[cfg(unix)]
    async fn adopt_with_exit_hook(
        &self,
        tasks: &dyn Tasks,
        pty_registry: &PtyRegistry,
        adopted: AdoptedPtySpec,
        ready_tx: oneshot::Sender<Result<PtyReady, String>>,
        exit_hook: Option<PtyExitHook>,
    ) -> Arc<TaskHandle>;
}
```

No default body: an implementation that cannot adopt says so itself. Implementations: `NativePtySpawner` (calls `PtyRuntime`), and the two
`UnusedPtySpawner` doubles of `tddy-coder` (`src/session_participant/mod.rs`, `tests/participant_host_port.rs`), which panic as their other method does.

**Engine first** (recipe: `engine-recipe.md`), not yet tried:

```jsonl
{"op":"move_cluster_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-pty/api/spawner.rs","path":"spawner"},"also":[{"kind":"symbol","file":"packages/tddy-pty/api/spawn.rs","path":"spawn"},{"kind":"symbol","file":"packages/tddy-pty/api/registry.rs","path":"registry"},{"kind":"symbol","file":"packages/tddy-pty/api/exit_status.rs","path":"exit_status"},{"kind":"symbol","file":"packages/tddy-pty/api/terminal_variables.rs","path":"terminal_variables"}],"to":"packages/tddy-pty/contract","name":"tddy-pty-contract","reexport":"glob"}
```

The origin is an `api/` with no `Cargo.toml`, so a refusal is likely. Then, and only then, a hand move, with the refusal in `## Decisions` and an
entry in `docs/dev/todo/`. `AdoptedPtySpec` is one item: `move_item` to a module of its own, then `move_module_to_crate`.

### 2. The fixture

`packages/tddy-pty/testing/src/lib.rs`:

```rust
/// Opens a test's terminals: a real pseudo-terminal of this host, running the program asked for.
pub fn a_pty_spawner() -> Arc<dyn PtySpawner>
```

About 200 lines. It must keep what suites of its callers rely on:

- the child's environment: `PtyEnvBase`, no GitHub token variable, `TERMINAL_VARIABLES`;
- `spawn failed: …` on `ready_tx` when the program is missing;
- the registry entry before the ready signal, and the capture sized with the PTY;
- output drained before the exit is reported, then the exit hook, then the registry removal;
- a cancel that kills the child and runs the hook; `ExitCodeInOutput` read from the capture.

`adopt_with_exit_hook` panics and names the wiring tests: no caller's suite adopts. Its own `tests/` prove each line of this list, and
`tddy-pty/tests/` keeps proving them for the real one.

### 3. The manager

`cli_session_manager.rs`:

```rust
pub fn set_pty_spawner(&self, ptys: Arc<dyn PtySpawner>)
pub fn with_pty_spawner(self, ptys: Arc<dyn PtySpawner>) -> Self   // the same slot, for a manager no host is built over
fn pty_spawner(&self) -> anyhow::Result<Arc<dyn PtySpawner>>       // "no PTY spawner is installed in this session manager"
```

The slot is a `RwLock<Option<…>>` beside `user_terminals`. `spawn_tool_on` asks for it first, before it takes a start sequence, so a refused spawn
leaves no trace. `new` and `with_tasks` keep their signatures.

`pty_runtime.rs`: `PtyRuntime::spawn_with_exit_hook` gains `ptys: &dyn PtySpawner` (seven parameters, the limit). `PtyRuntime::spawn` has no caller and goes.
`spawn_supervised_tool` has its hook, its sender and the spec already; it reads the slot itself.

`BUILD.bazel`: `//packages/tddy-pty` becomes `//packages/tddy-pty/api` and `//packages/tddy-pty/terminal:tddy-pty-terminal`. `Cargo.toml` keeps
`tddy-pty`, which stands for the `:api`, as in `tddy-terminal-rpc`, and gains `tddy-pty-terminal`.

### 4. The wiring

- `HostAssembly` (#1686) gains `pub ptys: Arc<dyn PtySpawner>`. `DaemonSessionHost::new` installs it in the manager it is given, where it already
  installs the tmux runner. `a_host_assembly()` takes `a_pty_spawner()`.
- `tddy-daemon/src/runtime/mount_host.rs`: `ptys: Arc::new(tddy_pty::NativePtySpawner)`. Check by reading that nothing spawns on the shared manager
  before the host is built; `set_user_terminals` already relies on that.
- `tddy-session-driver/src/session.rs` builds no host: `CliSessionManager::new(…).with_pty_spawner(Arc::new(tddy_pty::NativePtySpawner))`.

### 5. Managers that no host is built over

Each gets `.with_pty_spawner(tddy_pty_testing::a_pty_spawner())` if it spawns. Upper bounds, by grep:

| Crate | Files | Note |
|---|---|---|
| `tddy-cli-sessions` | 11 | 5 in `src/` (unit tests), 6 in `tests/` |
| `tddy-agent-launch` | 14 | 4 in `src/`, 10 in `tests/` |
| `tddy-session-lifecycle` | 23, about 67 sites | those with more managers than hosts |
| `tddy-session-split` | 2 | both |

`tddy-daemon-rpc`, `tddy-daemon`, `tddy-room-testkit`, `tddy-session-files` and `tddy-telegram-control` hand their managers to a host, so they should need
no edit. Seven files of `tddy-session-lifecycle/whole/` build more managers than hosts (`host_launch_one_call_start`, `managed_codebase_workflow`, and five
of `worktree-tests`): read whether a helper builds the host; one that does not gets `NativePtySpawner`.

### 6. Suites that keep the real pump

Four suites assert what the real pump does in order. They move with `move_test_binary_to_crate` from `packages/tddy-cli-sessions/tests/` to
`packages/tddy-cli-sessions/whole/wiring-tests`, and pass `NativePtySpawner`: `exit_hook.rs`, `agent_end.rs`, `capture_recorder.rs`,
`agent_env_allow_list.rs` (676 lines). None uses `tests/support/`. Add their Bazel targets by hand and compare test names before and after.

The assembly of `tddy-session-lifecycle/whole/` and `tddy-daemon/tests` suites that run a terminal overrides the field with `NativePtySpawner`; the
others keep the fixture.

### 7. New tests

- `tddy-cli-sessions`, unit: a manager with no spawner refuses a terminal by name, and lists none afterwards.
- `whole/wiring-tests`, `brokered_terminal.rs`: a master handed over by a double of `UserTerminals` is adopted, its output is read, and its exit ends the
  terminal. Nothing covers this path through the manager today.

### 8. Lists and documents

- Root `BUILD.bazel` (both lists), workspace members, `Cargo.lock`, `crates.json`; a `README.md` in each new part.
- `bazel/acceptance/*.txt`: the lists that name the four moved suites.
- `tddy-pty/docs/architecture.md`, `tddy-cli-sessions/docs/module-layout.md`, and the two code-issue records of `pty_spawn.rs`, which is over the line budget
  and must not grow.

## Decisions

- **The tests get a fixture; their suites do not move.** #1601 left this row because a deep module's tests may not link `tddy-pty`. The alternatives:
  moving about 75 suites to wiring parts, or waiting for n71, n75 to n80 to move them. The row then waits for the end of the streak. A fixture that runs
  a real program is what `tddy-sandbox/testing` and `tddy-cli-sessions/tests/support/own_user_processes.rs` are already. **This is the point to
  challenge:** the fixture repeats about 200 lines of a pump, and a fault in the real one shows only in the wiring suites and in `tddy-pty/tests`.
- **The port moves to a contract.** A library for tests may depend on libraries and contracts only, and so may `tddy-session-lifecycle/contract`.
  `tddy-task` has the same three parts.
- **Not reclassifying `tddy-pty` as a library.** It opens terminals and runs threads; the guide records that correction.
- **The spawner is installed by the host, not passed to `new`.** The manager is built at 306 places in 193 files, and many never spawn. `HostAssembly` is a struct the compiler
  checks, so the daemon cannot omit it.
- **Contract self-review:** one row, one edge; each of the three implementation names has an end in steps 1 and 3. The signatures were not compiled and
  the engine was not run.
