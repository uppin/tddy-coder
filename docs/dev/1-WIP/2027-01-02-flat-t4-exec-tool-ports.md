# flat-t4 n85a: agent launch is given the start ledger and a main's tool names (#flat-t4 85a)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- The start ledger gets a port in `tddy-tool-engine/api`: open it, read a start, begin a recorded start. Its value types move there.
- Agent launch is given the ledger and the tool names a project's main may call, through the `SessionTools` the host already holds (#1724).
- `tddy-agent-launch` stops naming `tddy-tool-engine`, its tests included.
- The wired daemon behaves as before. No RPC, no message on the wire, no record on disk and no log line changes.

## Rows cut

| Row | From | To |
|---|---|---|
| P34 | `tddy-agent-launch` | `tddy-tool-engine` |

Node 85 was planned for P151 (`tddy-daemon-rpc` → `tddy-tool-engine`), in three slices. P151 is about 50 source files over every tool family,
so no first slice cuts it. A slice that only moved types would cut nothing and is not worth a PR. The start ledger is the one family P34 needs
too, so this slice takes that family whole and cuts P34. **P151 stays**; see _Left of node 85_.

## Every use, on `71be93a15`

P34, under `packages/tddy-agent-launch`:

| Place | Use | Goes to |
|---|---|---|
| `src/conversation_spawn_handler.rs:3`, `:133` | `StartLedger::recovered_in_session_dir` | the port, § 2 |
| `src/conversation_start.rs:14-17`, `:50-77`, `:85-92` | `begin_recorded_start_with`, `StartLedger`, and the values `StartHandle`, `StartState`, `StartedSessionDetails`, `StartedSessionListing` | the port, § 2; the values from the interface, § 1 |
| `src/project_home_launch.rs:66-67`, `:100` | `read_only::project_home_allowed_tools` | `OfferedTools`, § 3 |
| `src/project_home_launch/project_home_launch_tests.rs:146`, `:192-220` | the same list | a list the test gives |
| `src/claude_cli_spawn_steps/claude_cli_spawn_steps_tests.rs:415` | the same list | a list the test gives |
| `BUILD.bazel:62` | the dep | deleted; `:api` is already there |

`Cargo.toml` keeps `tddy-tool-engine`: an interface has no Cargo package of its own, as for the other interfaces.

P151, the start-ledger family only, under `packages/tddy-daemon-rpc`:

| Place | Use |
|---|---|
| `src/exec_tool/project_home/daemon_home.rs:51`, `:241-248` | `StartLedger::recovered_in_session_dir` in `start_ledger_of` |
| `src/exec_tool/project_home/port.rs:19`, `:128`, `:152-173` | `StartHandle`, `StartLedgerRecord`, and the ledger |
| `src/exec_tool/work_item_git_tools/group_legs/ports.rs:14` | `StartHandle`, `StartLedgerRecord` |
| `src/exec_tool/work_item_git_tools/group_legs/spawn_leg.rs:12`, `:234` | `StartState`, `StartHandle` |
| `src/exec_tool/work_item_git_tools/item_git_legs.rs:1` | `StartState` |
| `whole/worktree-tests/tests/work_group_session_acceptance.rs:39` | `StartHandle`, `StartLedgerRecord`, `StartState` |

## Boundaries

- No new package and no new part. `tddy-tool-engine/api` gains the crates `anyhow` and `futures-util`, both already in the engine's manifest, and the
  library `//packages/tddy-rpc`.
- Edge lost: P34. The tests-only `tddy-session-lifecycle/whole/worktree-tests` and `.../wiring-tests` gain `tddy-tool-engine`, where a suite needs the real tools.
- The ledger cannot be a library part: its port takes `StartSessionEvent` of `tddy-service-interface`, which is an interface, and a library may not use one.
- No external crate new to the workspace, no allowlist row added, no stub.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`.

## Placement

**Streak:** `#flat-t4`, node 85, slice a
**Unit:** standalone, one PR
**Base:** `master`, once #1724 has landed. Until then this branch sits on #1724's head, `71be93a15`, which sits on #1717
**Branch:** `feature/flat-t4/exec-tool-ports`

## Dependencies

**Needs #1724 (n79)**, and through it #1717: `SessionTools`, its builder `with_session_tools` and the test double are theirs. Do not build them here.

| PR | Overlap |
|---|---|
| #1720 (n24c) | `tddy-agent-launch/{BUILD.bazel, src/conversation_start.rs, src/launch_ports.rs}`, lifecycle `handler_state.rs`. Other lines. Any order |
| n24d (`feature/flat-t4/lifecycle-host-service`) | lifecycle `handler_state.rs`, `svc_host_builders.rs`. Any order |
| #1718 (n84b) | `tddy-agent-launch/{BUILD.bazel, Cargo.toml}`; `tddy-daemon-rpc/src/exec_tool`: `daemon_home.rs`, `port.rs`, `item_git_legs.rs`. Path edits. Any order |
| #1687 (n46b) | `tddy-agent-launch/{BUILD.bazel, Cargo.toml}`, `project_home_launch_tests.rs`. Any order |
| #1707 (queue-truth) | `tddy-tool-engine/src/{lib.rs, read_only.rs}`. Any order |
| #1728 (n45b) | The same host builders and suites, once it is built. Any order |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P34.json` is deleted.
- [x] `//tools/flat-dependencies:all` with it deleted: `guard_test` fails on exactly this edge (1 of its 65 tests); the other three targets pass.
- No stubs are pushed.

## Plan

### 1. Values: items that move, unchanged

To the new file `packages/tddy-tool-engine/api/start_ledger.rs`, with their docs, derives and serde attributes:

| From | Items |
|---|---|
| `src/start_ledger.rs` | `GET_SESSION_START`, `CANCEL_SESSION_START`, `StartHandle`, `StartState`, `StartStep`, `StartCloneProgress`, `StartLedgerRecord`, `StartedSessionListing`, trait `StartedSessionDetails` |
| `src/start_ledger/remote_calls.rs` | `MAX_REMOTE_CALLS`, `RemoteCallOutcome`, `RemoteCallRecord`, `InFlightRemoteCall` |

Stays in the engine: `StartLedger`, `begin_recorded_start`, `begin_recorded_start_with`, `RECOVERED_LEDGERS`, `progress_fold`, and `remote_call_record`, which scrubs credentials.

Engine-able: **no**. Each is an item that leaves a file that stays and goes to another crate, which the restructure engine does not do. Hand move (operator, 2027-01-02).

No re-export is left behind. Every caller is re-pointed to `tddy_tool_engine_api::api::start_ledger`:

- the engine: `project_home_catalogue.rs:50`, `project_home_tools.rs:64`, `start_ledger.rs`, `start_ledger/{progress_fold, remote_calls}.rs`;
- its tests: `automation_tools`, `metrics_tools`, `project_home_{inbox,lifecycle,terminal,turn,watch,watch_stream}_tools`, `session_display_name_reports`,
  `start_ledger`, `start_ledger_base`, `start_ledger_target_branch`. None moves to another crate;
- `tddy-daemon-rpc`: the six files of the second table above.

### 2. The ledger port

In the same file:

```rust
/// The events of a start, as `StreamStartSession` answers them.
pub type StartEvents = Pin<Box<dyn Stream<Item = Result<StartSessionEvent, tddy_rpc::Status>> + Send>>;

/// The starts one orchestrator session asked for.
#[async_trait]
pub trait SessionStartLedger: Send + Sync {
    fn read(&self, start_id: &str) -> anyhow::Result<StartLedgerRecord>;
    async fn begin(
        &self,
        events: StartEvents,
        details: Option<Arc<dyn StartedSessionDetails>>,
    ) -> Result<StartHandle, String>;
}

/// Opens the ledger of a session, its interrupted starts recovered.
pub trait StartLedgers: Send + Sync {
    fn recovered_in_session_dir(
        &self,
        session_dir: &Path,
        fs: Arc<dyn Fs>,
    ) -> anyhow::Result<Arc<dyn SessionStartLedger>>;
}
```

- `StartLedger` implements the first over its own `read` and `begin_recorded_start_with`; a unit struct `EngineStartLedgers` in `src/start_ledger.rs` implements the second.
  The code, its error text and its log target stay where they are.
- `SessionTools` (`api/session_tools.rs`) gains `pub starts: Arc<dyn StartLedgers>`. It is built in two places: `src/engine_exec_tools.rs::session_tools()` and the lifecycle
  double `connection_service/session_tools_double.rs`.
- `LaunchSessions` (`tddy-agent-launch/src/launch_ports.rs`) gains `pub session_tools: Option<SessionTools>`. Its one constructor is
  `DaemonSessionHost::launch_sessions()` in `handler_state.rs`, which fills it from `self.installs.session_tools.clone()`.

```rust
impl LaunchSessions {
    /// The ledger of the starts the session kept in `session_dir` asked for.
    pub fn start_ledger_in(&self, session_dir: &Path) -> anyhow::Result<Arc<dyn SessionStartLedger>>;
    pub async fn begin_recorded_start(
        &self, request: StartSessionRequest, os_user: &str, ledger: Arc<dyn SessionStartLedger>,
    ) -> anyhow::Result<StartHandle>;
    pub async fn cancel_recorded_start(
        &self, ledger: &dyn SessionStartLedger, start_id: &str, session_token: &str,
    ) -> anyhow::Result<()>;
}
```

`GrillMeConversationSpawnHandler::start_ledger` and `DaemonProjectHome::start_ledger_of` call `start_ledger_in`. The second keeps its check of the session id first.
The builder confirms that `DaemonProjectHome`'s `fs` and the launch's are the same one; if a host can give two, `start_ledger_in` takes the `fs`.

### 3. A main's tool names

- `OfferedTools` (`api/offered_tools.rs`) gains `fn project_home_allowed_tools(&self) -> Vec<String>;`. The engine answers with `read_only::project_home_allowed_tools()`,
  and a unit test pins that the two are equal.
- `MainAgentFlags` carries `allowed_tools: Vec<String>`; the associated function `MainAgentFlags::allowed_tools()` goes.
- The launch plan reads the list for an orchestrator only, and **after** the session token is minted, so the refusals up to there keep their order. What can still fail after it is the lookup of `tddy-tools` and the write of the prompt.

### 4. Tests

| Suite | Change |
|---|---|
| `tddy-agent-launch` unit tests, 2 files | assert the list they give. What the real list holds stays pinned by the engine's own tests |
| lifecycle `src/connection_service/stack_child_spawn_tests.rs`, three tests | the double gains a small in-memory ledger, about 45 lines |
| `tddy-session-lifecycle/tests/{project_home_support/mod.rs, agent_registry_support/mod.rs:1093, antigravity_orchestrator_acceptance.rs:157}` | their hosts launch mains, so they are given session tools |
| `whole/worktree-tests`: `orchestrator_session_acceptance.rs:225`, `ensure_project_home_session_acceptance.rs:536`; `whole/tools-cli-tests/tests/cli_spec_features_acceptance.rs:183` | assert real tool names, so they are given the engine's `session_tools()` |

The support files are shared between the crate's own tests, which may not name the engine, and the wiring parts, which may. Use the pattern of `tests/host_git/fixture.rs`: one
`tests/session_tools/fixture.rs` that gives the double, or the engine's tools behind a feature of the wiring part.

To check while building: every other host that launches a main or starts a conversation in `tddy-daemon/tests`, `tddy-daemon-rpc` and `tddy-session-files/whole`.
`tddy-daemon-rpc`'s `test_util.rs:82` and `tests/support/mod.rs:508` already install the tools.

No suite moves to another crate.

## Where a seam changes behaviour

Only on a host that was given no `SessionTools`. The daemon always gives them (`tddy-daemon/src/runtime/mount_host.rs`). Such a host now refuses, as `failed_precondition`, in #1724's wording:

| Call | Before | Now |
|---|---|---|
| launch a project's main, Antigravity's included | launched | `this host has no exec tools installed, so it cannot launch a project's main` |
| begin, read or cancel a recorded start | done | `this host has no exec tools installed, so it cannot record a start` |

## Left of node 85

| Slice | What | Row |
|---|---|---|
| 85b | the port families of `tddy-daemon-rpc` that are not the work queue: project home, messages, tasks, automations, metrics | none alone; fold with 85c if it stays small |
| 85c | the work-queue families, after #1707 and #1708; then the `execute_*` entry points, and the suites that drive the real engine move to `whole/` | P151 |

## Decisions

Taken by the planning agent, 2027-01-02.

1. **The slice cuts P34, not nothing.** Alternative: types of P151 only, as first planned. It would be a PR of path edits with no row to show for it.
2. **The ledger goes into `SessionTools` as a fourth port.** Alternative: a field and a builder of its own on the host. A host that runs exec tools but cannot record the starts they ask for is not a state worth having.
3. **No fallback to an engine ledger** when none is installed: a named refusal.
4. **No compatibility re-export** of the moved values from `tddy_tool_engine::start_ledger`.
5. **Hand moves** (operator, 2027-01-02).
6. **Self-review of the contract against this changeset:** the one deleted row is the one the plan cuts; P151 is not deleted, because the plan leaves it.
7. **P31 and P13 stay.** They are the other rows out of `tddy-agent-launch`, and belong to node 75.

## Green wave

After #1724. Can be built beside n24d.
