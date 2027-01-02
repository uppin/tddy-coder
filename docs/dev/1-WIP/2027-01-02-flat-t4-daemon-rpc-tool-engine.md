# flat-t4 n85c: the RPC handlers are given the tool engine through ports (#flat-t4 85c)

**Type**: Refactor
**Complexity**: 4/5 with the suites in a PR of their own (_The split_); 5/5 as one PR
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-rpc` stops naming `tddy-tool-engine`. It names the engine's interface, contract and session-tools library, and is given what runs the tools.
- The port traits and values of the project-home, automation, metrics and LSP-root families move to `tddy-tool-engine/api`.
- The names of those tools, and the rules over names alone, move to the library `tddy-tool-engine/session-tools` (made by 85b).
- The `exec_tools.ExecToolService` adapter moves to `tddy-daemon-rpc`, beside the adapters of its other three families.
- Behaviour is identical: names, schemas, offered lists, answers, refusal texts and the order in which a tool's family is looked up.

## Rows cut

**P151** (`tddy-daemon-rpc` → `tddy-tool-engine`). No row is added, and no test-only edge takes its place.

## The split

The guard counts the edges of tests too, so P151 can go only when no suite of `tddy-daemon-rpc/tests` needs the real engine. That was 21 suites (about 9,700 lines), not the eleven 85b estimated. They went first, in a part of their own. Two more, `project_home_start_target` and `start_options`, ran a main's tools on the engine linked into the handlers, so they move in this PR, when the handlers go through the port:

| PR | What | Row | Needs |
|---|---|---|---|
| **85c-1** (#1747) | 21 suites to a new part `whole/tool-tests`; `test_util` and `tests/support` stop installing the engine | none | #1724, which is on `master`. Not #1732, not #1738 |
| **85c** (this PR) | the seams, and the cut | P151 | 85c-1 and #1738 |

85c-1 can be built at once, beside #1738. The package limit is 10,000 lines.

## Every use, on `83cd4d8ad`, without what #1738 removes

**33 files of `src/`:** `families.rs`, `test_util.rs` (85c-1), and under `src/exec_tool/`:
`lsp_roots`, `notification_relay`, `orchestrator_reach`, `path_access`, `ports`, `project_home`, `project_home/{answer, automations, caller, daemon_home, lifecycle, metrics, notify, port, terminal, turn}`,
`project_home_{inbox, remote, session_follow, start_options, watch_stream, watches}`, `role_guard`, `session_messages`, `session_messages/inbox_watch`, `task_tools`, `watch_events`,
`work_item_git_tools/{item_git_legs, group_legs/{member_worktree_leg, ports, spawn_leg}}`.

**Suites that stay in `tests/`:** `project_update_delete_acceptance.rs:1098` (a tool name), `rpc_handlers_acceptance.rs:31,91,173` (the service adapter; the engine on its host, which no test of it uses), `support/mod.rs:52,508`.

**Outside the package:**

| Place | Use | After |
|---|---|---|
| `tddy-daemon/src/runtime/tasks.rs:153` | `ExecToolServiceImpl` | from `tddy_daemon_rpc` |
| `tddy-daemon-rpc/whole/coding-agent-tests/tests/exec_tool_approval_{route, release_on_disconnect}.rs` | `ExecToolServiceImpl` | the same |
| `tddy-daemon-rpc/whole/wiring-tests/tests/approval_round_trip_through_the_tool_client.rs` | `build_exec_tool_entry` | the same |
| `tddy-session-driver/src/server.rs` | `terminal_keys`, `terminal_grid_answer` | the trait `TypingTerminal` from the interface; the functions stay. It is a wiring node |
| `tddy-session-activity/src/session_watches.rs:43`, `tests/session_watches_unit.rs:285` | `api::watch` constants | from the contract |
| `tddy-session-lifecycle/src/connection_service/session_tools_double.rs`, `tests/session_tools/fixture.rs` | build a `SessionTools` | three more fields |
| `tddy-tool-engine/tests/` (about 20 suites), `whole/wiring-tests/tests/{delivery_route_of_shipped_agents, reach_listed_worktrees}.rs` | the moved items | `use` lines |

The suites of the other `whole/` parts, `tddy-daemon` and `tddy-room-testkit` may name the engine: they are wiring.

## Boundaries

- New edges: `tddy-daemon-rpc` → `tddy-tool-engine/{contract, session-tools}`; `tddy-session-activity` → `tddy-tool-engine/contract`; and `tddy-tool-engine/api` → `tddy-automations/api`, `tddy-discovery/api`,
  `tddy-worktree-service/api`, `tddy-worktree-service/rules`, `tddy-git-exec/contract`, `tddy-task/terminal`. All are interfaces, contracts or libraries. None of them reaches `tddy-tool-engine/api`, so there is no cycle.
- No external crate, no stub, no re-export left behind. `tddy_tool_engine::project_home_tools` re-exports names of its siblings today; callers go to the new owner.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`.

## Placement

**Streak:** `#flat-t4`, node 85, slice c
**Unit:** standalone, one PR
**Base:** `master`. The branch sits on #1738 (`feature/flat-t4/session-tool-families`, `83cd4d8ad`), which sits on #1732
**Branch:** `feature/flat-t4/daemon-rpc-tool-engine`

## Dependencies

| PR | Relation |
|---|---|
| #1732 (85a), #1738 (85b) | **needed**: the start ledger in `SessionTools`; the contract and the library |
| 85c-1 | **needed**: see _The split_ |
| #1739 (24e, P138) | **land it first.** It edits `exec_tool.rs`, `families.rs` and seven more files of this PR: other lines, and the same manifest lists |
| #1733 (24d) | `tddy-session-lifecycle` only; any order |
| n86 (P122, P146, P148) | after this |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `tools/flat-dependencies/allowlist/P151.json` is deleted.
- [x] `//tools/flat-dependencies:all` fails on exactly that edge: see _Decisions_ 9.
- [ ] It passes after the work.

## Plan

### 1. Names and rules to `tddy-tool-engine/session-tools`

New modules. The library may not use the interface, so the three names the interface holds today move here with the rest.

| Module | Items |
|---|---|
| `tool_names` | every name constant of the project-home, automation, metrics, LSP-root, watch and follow families, and `START_SESSION`, `GET_SESSION_START`, `CANCEL_SESSION_START` (from `api/start_session_args.rs`, `api/start_ledger.rs`) |
| `tool_rules` | `fn(name: &str) -> bool`, bodies unchanged: `is_project_home_tool`, `is_project_home_git_tool`, `is_project_home_target_tool`, `is_worktree_target_tool`, `is_conversation_spawner_tool`, `is_conversation_spawner_scoped_tool`, `is_project_home_allowed_tool`, `is_read_only_tool`, `is_reach_tool`, `is_lsp_root_tool`, `is_orchestrator_lsp_tool`, `is_automation_tool`, `is_metrics_tool`, `is_project_home_{answer, inbox, lifecycle, notify, terminal, turn, watch, watch_stream}_tool` |
| `target_host` (from 85b) | `retarget_args(args_json: &str, codebase: &CodebaseHalf) -> String` |
| `watch_stream_request` | `request_from(args: &Value) -> Result<WatchStreamRequest, String>` and its nine argument readers |
| `delivery_route` | `delivery_route_for(inputs: &DeliveryInputs<'_>) -> DeliveryRoute`, `DeliveryInputs` |

- `DeliveryInputs::agent: Option<&CodingAgentSpec>` becomes `agent_has_peer_name: bool`. The function reads nothing else of the spec, and `CodingAgentSpec` is an interface type. The caller, `project_home/port.rs`,
  passes `agents.for_session_type(..).is_some_and(|agent| agent.peer_name().is_some())`, the expression it already uses for the orchestrator.
- To `tddy-tool-engine/contract`: `WatchStreamRequest`, `DeliveryRoute`, and `WATCH_KINDS`, `MAX_EVENTS_PER_WAIT` with the rest of `api/watch.rs`, which is deleted.
- To `tddy-daemon-rpc`, its only caller: `provider_harness(query, agents)` and `models_agent(query, agents)` with `agent_of_session_type`, from `start_options.rs` into `exec_tool/project_home_start_options.rs`.

### 2. Values and port traits to `tddy-tool-engine/api`

Items only: definitions, `execute_*` and helpers stay in the engine's modules. Signatures are unchanged, except that the types named come from their new place.

| `api/` module | From `src/` |
|---|---|
| `project_home.rs` | `trait ProjectHomePort` (18 methods), `ListedSession`, `ListProjectSessionsResult`, `UnreachableHost`, `WorktreeEntry` with its `From<WorktreeSnapshotRow>`, `TerminationAnswer`, `RefreshQueued` |
| `project_home_answer.rs` | `trait ProjectHomeAnswerPort: ProjectHomePort` |
| `project_home_inbox.rs` | `trait ProjectHomeInboxPort: ProjectHomePort`, `NotificationsPage`, `NO_NOTIFICATION_LOG` |
| `project_home_lifecycle.rs` | `trait ProjectHomeLifecyclePort: ProjectHomePort`, `NO_LIFECYCLE` |
| `project_home_notify.rs` | `trait ProjectHomeNotifyPort: Send + Sync`, `OperatorNotice` |
| `project_home_terminal.rs` | `trait ProjectHomeTerminalPort: ProjectHomePort` |
| `project_home_turn.rs` | `trait ProjectHomeTurnPort: ProjectHomePort`, `TurnDelivery`, `ResumeOutcome`, `NO_TURN_DELIVERY`, `NO_RESUME` |
| `project_home_watch.rs` | `trait ProjectHomeWatchPort: ProjectHomePort`, `trait ProjectHomeWatchStreamPort: ProjectHomePort`, `WatchRequest`, `NO_SESSION_WATCHES` |
| `automation.rs` | `trait AutomationToolPort: ProjectHomePort`, `NO_AUTOMATIONS` |
| `metrics.rs` | `trait MetricsToolPort: ProjectHomePort`, `MetricAggregate`, `SeriesListing`, `MetricQuery`, `NO_METRICS` |
| `lsp_roots.rs` | `trait LspRootPort: Send + Sync`, `AddLspRootArgs`, `AddedRoot` |
| `follow.rs` (exists) | `SessionActivity`, `TranscriptItem`, `ToolCallBodies` |
| `start_options.rs` | `StartOptions`, `StartOptionsQuery`, `LabelledChoice`, `ProviderRouteChoice`, `DerivedHostChoice`, `ModelChoices`, `AgentEffortLevels` |
| `typing.rs` | `trait TypingTerminal: Send + Sync` |

The traits' default bodies, which refuse, go with them: they are part of the contract of a host that does not serve a family.

### 3. Three ports, in `SessionTools`

```rust
// api/project_home_tools.rs
/// Everything the host answers a main's tools from.
pub trait ProjectHomeHost: ProjectHomeAnswerPort + ProjectHomeInboxPort + ProjectHomeLifecyclePort + ProjectHomeNotifyPort
    + ProjectHomeTerminalPort + ProjectHomeTurnPort + ProjectHomeWatchPort + ProjectHomeWatchStreamPort
    + AutomationToolPort + MetricsToolPort {}
impl<T> ProjectHomeHost for T where T: /* the same ten */ {}

pub struct HomeToolCall<'a> { pub fs: &'a Arc<dyn Fs>, pub home: &'a HomeCaller, pub tool_name: &'a str, pub args_json: &'a str }
pub struct LspRootToolCall<'a> { pub caller: &'a HomeCaller, pub tool_name: &'a str, pub args_json: &'a str }

#[async_trait]
pub trait ProjectHomeTools: Send + Sync {
    /// Run a project-home, automation or metrics tool against `host`.
    async fn execute(&self, host: &dyn ProjectHomeHost, call: HomeToolCall<'_>) -> ToolOutcome;
    /// Run `AddLspRoot`, `RemoveLspRoot` or `ListLspRoots` against `roots`.
    async fn execute_lsp_root(&self, roots: &dyn LspRootPort, call: LspRootToolCall<'_>) -> ToolOutcome;
}

// api/reach.rs
pub struct ReachRoots { pub home: PathBuf, pub roots: Vec<PathBuf>, pub worktrees: Option<ReachWorktrees> }
pub struct ReachWorktrees { pub git: GitProgram, pub roots: Vec<PathBuf> }

/// Builds a reach; symlinks in the roots are resolved here, once.
pub trait SessionReaches: Send + Sync {
    fn over(&self, roots: ReachRoots) -> Arc<dyn SessionReach>;
}
#[async_trait]
pub trait SessionReach: Send + Sync {
    fn roots(&self) -> &[PathBuf];
    fn resolve(&self, arg_path: &str) -> Result<PathBuf, String>;
    fn check_listed(&self, files: Option<&dyn WorktreeFiles>, path: &Path) -> Result<(), String>;
    fn lsp_root_for(&self, fs: &dyn Fs, args: &serde_json::Value, added_roots: &[PathBuf]) -> Result<PathBuf, String>;
    async fn execute(&self, fs: &dyn Fs, files: Option<&dyn WorktreeFiles>, tool_name: &str, args_json: &str) -> ToolOutcome;
}

// api/typing.rs
#[async_trait]
pub trait TerminalTyping: Send + Sync {
    /// Type `text`, wait for its echo, press `submit_key`. `None`: nothing was waited on.
    async fn paste_and_submit(&self, terminal: &dyn TypingTerminal, text: &str, submit_key: &str, bracketed_paste: bool)
        -> Result<Option<bool>, String>;
}
```

`SessionTools` gains `project_home: Arc<dyn ProjectHomeTools>`, `reaches: Arc<dyn SessionReaches>` and `typing: Arc<dyn TerminalTyping>`. The engine implements them on `EngineExecTools` or beside it, in new small modules, and
`session_tools()` fills them, so `tddy-daemon/src/runtime/mount_host.rs` does not change.

- `ProjectHomeTools::execute` in the engine is the chain of `DaemonProjectHome::execute` (`daemon_home.rs:166-218`), in the same order: notify, answer, inbox, watch stream, watch, automation, metrics (with
  `SystemTime::now()`), turn, lifecycle, terminal, else `execute_project_home_tool` with `host.git_program()`. A git that does not resolve answers `{"error": <text>}` with the same text: both read the same `io::Error`.
- `SessionReach` is implemented by today's `ReadReach`. `lsp_root_for` is `lsp_root_for_on`, `execute` is `execute_in_reach_on`.
- `paste_and_submit` is `encode_typing(Some(text), &[submit_key], bracketed_paste)`, then `type_into(.., &EchoWait::default())`, errors as text.

### 4. The handler

- `DaemonSessionHost` gains the getter `session_tools() -> Option<SessionTools>` in `handler_state.rs`; `ExecToolRpcHandler` holds it, and a method `session_tools_to(&self, what: &str) -> Result<&SessionTools, Status>`
  that refuses with the text agent launch uses: "this host has no exec tools installed, so it cannot {what}".

| File | Change |
|---|---|
| `project_home/daemon_home.rs` | `DaemonProjectHome` holds `SessionTools`; `execute` calls the port. 23 imports go |
| `project_home/automations.rs` | `run_automation_tool` calls the same port: no earlier branch of the chain matches an automation tool |
| `project_home.rs` | `session_tool_catalog` asks `offered.offered_to(OfferedToolsQuery { .. })` with `sessions_base: Some(..)`, which is the two calls it makes now; "the work tools are refused: {e}" stays |
| `orchestrator_reach.rs`, `path_access.rs`, `role_guard.rs`, `ports.rs` | `granted_write` and `granted_write_path` take `&dyn SessionReaches`; `DaemonPathAccess::reach` is an `Arc<dyn SessionReach>`; the role guard returns the refusal of a host with no tools, for an orchestrator's write only |
| `lsp_roots.rs` | `execute_lsp_root`, and `reach.lsp_root_for` |
| `project_home/turn.rs`, `watch_wake.rs`, `automation_runner.rs` | `paste_and_submit_to` takes `&dyn TerminalTyping`; the waker and the runner each keep an `Arc` of it. Four calls |
| `families.rs` | its own `ExecToolServiceImpl` and `build_exec_tool_entry` |
| the other 20 | `use` lines |

### 5. The service adapter

`src/exec_tool_service.rs` (`trait ExecToolHandler`, `ExecToolServiceImpl`) and `build_exec_tool_entry` move to `tddy-daemon-rpc/src/exec_tool_service.rs` and `exec_tool_entry.rs`, with the unit test
`names_the_service_family_l_moves_to`. The handler here is the trait's only implementor. `EXEC_TOOL_SERVICE` stays in the interface. The engine's README (lines 150 to 223) and `tddy-daemon-rpc/docs/architecture.md` say where it is.

### 6. Tests that move with their item

`conversation_spawner_scope` (the first two of its three tests), the four tests of `project_home_target_host` that read no definition, the unit test of `delivery_route`, and
`only_read_and_search_tools_are_read_only`, to `session-tools`, if they name nothing of the engine by then. All others stay and change a path. **New tests**, written first, in the engine:

- the port reaches each of the eleven families in the order above: one call per family on a recording host;
- a git that does not resolve answers the same error through the port;
- in `tddy-daemon-rpc`: a host with no exec tools refuses a main's tool, an orchestrator's read and a wake's typing, each with the text above.

Check before the push: the names of all tests, before and after, are the same set plus these.

### 7. Manifests

`BUILD.bazel` and `Cargo.toml` of the five packages named above, `Cargo.lock` through `//:crates_repin` if it changes. The engine loses the dependencies nothing of it names any more.

## Plan of 85c-1, the suites

**Suites that run a real tool** (23 files, 127 tests, 8,843 lines), to `packages/tddy-daemon-rpc/whole/tool-tests/tests/`, class `wiring_tests_only`:

| Through | Suites |
|---|---|
| the local runner | `execute_tool`, `project_home_read_only_exec_tools`, `stream_execute_tool`, `tool_call_log`, `workspace_session_exec_tool` |
| the project-home tools | `cross_host_answer_wait`, `orchestrator_delivery`, `orchestrator_lsp`, `project_home_{answer_permission, answer_question, start_target, terminal_keys, terminal_read, terminal_styles, turn_control}`, `session_display_name`, `session_follow`, `spawn_capable_session_tools`, `spawner_read_scope`, `start_options`, `start_session_tool`, `terminate_session`, `worktree_operations_refusal` |

(each `<name>_acceptance.rs`)

- A new part, because `whole/wiring-tests` has 23,403 lines already and `whole/worktree-tests` would go over 10,000. It leaves `real-worktrees` off: `worktree_operations_refusal` tests a host without them.
- 18 of them use `tests/support` and two `tests/host_git`; they reach them by `#[path = "../../../tests/support/mod.rs"]`, as the other parts do. A feature `real-tools`, on in every `whole/` part, makes `tests/support` install the engine.
- `test_util::TestDaemon::from_host` stops installing the engine, and `test_service` gains a sibling that takes a `SessionTools`. In `whole/` and `tddy-daemon/tests` (62 files) each caller passes the engine, so no wiring suite changes what it runs on.
  In `tests/` a host has no tools and refuses by name. Five of the moved suites call `test_util` directly.
- `bazel/acceptance/*.txt` name these targets, and the new part goes in the root `Cargo.toml`, both lists of the root `BUILD.bazel` and `crates.json`.
- Complexity 3/5: no production line changes outside `test_util.rs`.
- To check in the build: whether a suite that stays starts a main, which needs a list of pre-approved tools. If so it is given the double of `tddy-session-lifecycle/tests/session_tools/fixture.rs`.

## Where a seam changes behaviour

Only on a host that was given no exec tools, which no program builds: it refuses a main's tools by name, where the engine was linked in and ran them.

## Decisions

Taken by the planning agent, 2027-01-02.

1. **Split in two, the suites first.** As one PR it is about 180 files. The alternative order is not possible: a suite that links the engine would be a new test-only edge.
2. **One port for eleven families**, with the host as one trait object. The alternative, an `execute_*` method for each family, puts the choice of family in two places.
3. **Names and name rules in the library, not behind the port.** They are pure, and the handler asks them before it has a caller. 85b said the role guard would ask `OfferedTools`; a rule in the library needs no plumbing.
4. **`delivery_route` goes to the library, not to the interface** as 85b and the engine session's trial had it. An interface holds no logic. One field changes for that, so this move is not engine-able as a whole module.
5. **The service adapter goes to `tddy-daemon-rpc`**, not its trait to the interface as 85b had it. It has one implementor, and the other three families keep theirs there.
6. **A reach is an object**, not a value passed to functions, so its roots are resolved once per call as now.
7. **The ports are fields of `SessionTools`**, not three more builders on the host: a host cannot run tools with part of them missing.
8. **`tddy-tool-engine/api` grows by about 1,100 lines and six dependencies**, so the packages that use it build again when `tddy-worktree-service/api` changes. Accepted: the traits name those types.
9. **Self-review of the contract:** `guard_test` fails on one edge, `tddy-daemon-rpc` → `tddy-tool-engine`, in 53 targets: the library and its tests. The other three targets pass. Nothing else was built or run.

Taken while building, 2027-01-02.

10. **Every move is a hand move (operator, 2027-01-02)**: no restructure engine, no rust-analyzer. `exec_tool_service.rs`, `exec_tool_entry.rs` and its unbundle test went with `git mv`; values, port traits, names and rules were moved item by item.
11. **Deviation: some new files were first written with shell heredocs, and two `use` lines of `api/follow.rs` added with `sed`**, against the rule that Rust is edited with the editor tools only. Before the engine's copies were removed, every moved item body in those files was compared with its original: they match, apart from doc links rewritten, paths qualified, and three doc comments that had been reworded and were put back. `TerminalTyping` is new.
12. **The interface does not depend on the session-tools library**; `WatchStreamRequest`, `WATCH_KINDS` and `MAX_EVENTS_PER_WAIT` are in the contract, and `START_SESSION` and the start-ledger names are in `tool_names`.
13. **The engine's modules `use` what moved out of them, without re-exporting it.** Callers and tests name the new owners.
14. **`provider_harness` and `models_agent` moved to `tddy-daemon-rpc`**, their one caller, which gains the contract crate `tddy-workflow`.
15. **Untested refusal**: a host with no exec tools refusing a wake's typing has no test of its own; the main's tool and the orchestrator's read have one (`tests/no_exec_tools_acceptance.rs`).

## Green wave

85c-1 now. This PR after 85c-1, #1738 and #1739.
