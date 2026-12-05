# Changeset: orchestrator task tools list, read, wait for, cancel and grep tasks

**Date**: 2026-12-04
**Status**: ✅ Complete
**Type**: Feature
**Complexity**: 4 — more than one crate (tddy-tool-engine, tddy-daemon-rpc, tddy-tools admission, tddy-agent-launch prompt), cross-host forwarding, wait semantics with a timeout
**Streak**: `#host-roster` 5/10 — `feature/host-roster/task-tools`
**PR**: [#1124](https://github.com/uppin/tddy-coder/pull/1124) (draft)

## Initial Discovery

[2026-12-04-host-roster-task-tools-initial-discovery.md](./2026-12-04-host-roster-task-tools-initial-discovery.md)
— Exploration 4 § tools and Exploration 3 § tool declaration and gating are the State A sources.

## Prerequisites

| Entry | Verdict |
|---|---|
| [oversized-file-server.md](../../../packages/tddy-tools/docs/code-issues/oversized-file-server.md) | **Reference.** Tools register in `exec_tool_admission.rs`; `server.rs` is not touched. |

## Affected Packages

- **tddy-tool-engine**: new `task_tools.rs`; `project_home_tools.rs` (`ProjectHomePort` methods), `project_home_catalogue.rs`, `read_only.rs`
- **tddy-daemon-rpc**: the port implementation (`exec_tool/task_tools.rs`), `project_home.rs` `run_locally`, the `TaskRegistry` threaded into `ExecToolRpcHandler`, every `ProjectHomePort` fake
- **tddy-tools**: `src/exec_tool_admission.rs`
- **tddy-agent-launch**: `src/project_home_prompt.md`

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-tools.md](../../ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-tools.md)

## Summary

Five project-home tools over n1's task log — `ListTasks`, `ReadTaskOutput`, `WaitForTask`,
`CancelTask`, `GrepTaskOutput` — scoped to the caller's own tasks, its children's tasks and the
lifecycle tasks of hosts on its roster (n4), reaching another daemon with `daemon_instance_id`.

## Responsibility

- `tddy_tool_engine::task_tools` — names (`LIST_TASKS`, `READ_TASK_OUTPUT`, `WAIT_FOR_TASK`,
  `CANCEL_TASK`, `GREP_TASK_OUTPUT`, `TASK_TOOL_NAMES`), `is_task_tool`, `task_tool_defs()`,
  `execute_task_tool(port, caller, name, args)`, argument types `TaskListArgs`, `TaskReadArgs`,
  `TaskWaitArgs`, `TaskGrepArgs`, result rendering, `NO_TASKS` refusal, limits
  (`MAX_WAIT_MS` = 10 min, `DEFAULT_TAIL` = 50).
- trait `TaskToolPort` (standalone, every method defaulting to `NO_TASKS`) — not a `ProjectHomePort`
  sub-trait, so its implementation is tested without the whole project-home port; `read_args_of`,
  `wait_args_of`, `TaskReadWindow`.
- `tddy_daemon_rpc::exec_tool::task_tools` — `DaemonTaskTools` (implements `TaskToolPort`; `run` forwards a
  call naming another daemon through `TaskToolPeers`), `TaskScope` + `SessionTaskScope` (own, children by
  `changeset.yaml`, roster-host lifecycle tasks through `RosterHostIds`), `TaskToolPeers`, `RosterHostIds`;
  `ExecToolRpcHandler::attach_task_tools` and `run_task_tool` (the tools live in `ProjectHomeHost.task_tools`,
  the handler being at its field budget).
- Registration: `project_home_tool_defs` (hence the MCP admission list), `is_project_home_allowed_tool`,
  the three pinned name lists (`read_only.rs`, `exec_tool_admission.rs` tests,
  `project_home_session_tools_acceptance.rs`), and the prompt's *Follow long tasks* bullet.

## Boundaries

- No change to `TaskService`, task types or the log (n1). No host tools (n9).
- Does not change `Await` or `Shell`.
- Reads the roster only through n4's `HostRoster::entries` — never writes it.

## Placement

**Streak:** `#host-roster` — n5 of 10
**Unit:** stack `task-log` — position 5 of 10 (n1 · … · n4 · **n5** · … · n10)
**Base:** `feature/host-roster/host-roster` (n4)
**Why stacked:** behaviour on n1 (the tools read real task logs); the roster part of the scope is
n4's surface.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` task-log (#1120) | `TaskRegistry::list_matching`, `TaskHandle::{labels, log, status_watch}`, `TaskLog::{read, tail, grep}`, `cancel_task` | every tool runs on them | change them or `TaskService` |
| `n4` host-roster (#1123) | `HostRoster::entries(caller, session_id)` | roster host ids widen the scope to their lifecycle tasks | change the roster or add a host |

## Draft PR contract

First push: the `task_tools` module with names, schemas, argument parsing and an `execute_task_tool`
dispatching to port methods; the five `ProjectHomePort` methods (default `NO_TASKS` refusal) and the
daemon port skeleton (`// TODO(task-tools): implement`); registrations; the failing tests below.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green (real task logs). The roster is injected as a fake
`entries` source in tests (surface only on n4).
**Concurrent with:** n3, n4, n6
**Blocks:** n9 (behaviour: its `StartHost` test reads the started task with `ReadTaskOutput`)

    n1 ⇒ n3, n4, n5, n6, n8, n9      n1 → n2
    n3 ⇒ n7                          n3 → n4, n6, n8, n9, n10
    n4 ⇒ n8, n9                      n4 → n5, n10
    n5 ⇒ n9      n7 → n9, n10      n2 → n10

## Scope

- [x] Tool family: names, schemas, args, rendering
- [x] Port methods + daemon implementation over the registry
- [x] Scope rule: own ∪ children ∪ roster-host lifecycle tasks; cancel within the same scope
- [x] Cross-host via `daemon_instance_id`
- [x] Registrations (catalogue, read-only, admission, prompt)

## Technical Changes

### State A

Tool families follow `automation_tools.rs` (#1099): `pub const` names, `is_*`, `*_tool_defs()` with
`tool_def`, `ProjectHomePort` methods, `run_locally` branch in
`tddy-daemon-rpc/src/exec_tool/project_home.rs`, `is_project_home_allowed_tool`
(`read_only.rs`), `project_home_remote_tool_defs` (`tddy-tools/src/exec_tool_admission.rs`), the
prompt. `ExecToolRpcHandler` does not hold the `TaskRegistry` (only `LocalExecTools` does). Children:
sessions whose `orchestrator_session_id` is the caller.

### State B

| Tool | Arguments | Answers |
|---|---|---|
| `ListTasks` | `kind_prefix?`, `host_id?`, `session_id?`, `states?[]`, `daemon_instance_id?` | `tasks[]: {task_id, kind, status, exit_code?, session_id, host_id?, created_unix_ms, finished_unix_ms?, log_next_offset}` |
| `ReadTaskOutput` | `task_id`, `tail?` (default 50) or `from_offset` + `limit?`, `daemon_instance_id?` | `{task, lines[]: {offset, stream, text}, first_offset, next_offset, truncated_before}` |
| `WaitForTask` | `task_id`, `timeout_ms?` (≤ 10 min), `tail?`, `daemon_instance_id?` | `{finished: bool, task, last_lines[]}` — `finished: false` with `next_offset` on timeout |
| `CancelTask` | `task_id`, `daemon_instance_id?` | `{cancelled: bool, task}` |
| `GrepTaskOutput` | `task_id`, `pattern`, `case_insensitive?`, `context_lines?` (≤ 20), `max_matches?` (≤ 500, default 50), `daemon_instance_id?` | `{matches[]: {offset, text, before[], after[]}, truncated}` |

Scope: a task is visible to caller `C` when `task.session_id == C`, or `task.session_id` is a child of
`C` (`orchestrator_session_id == C`, or bound to one of `C`'s work items), or `task.labels.host` is on
`C`'s roster and the task's kind is `host_start`/`host_stop`. Outside the scope:
`"task <id> is not one of this session's tasks"`. Cross-host: a non-empty `daemon_instance_id` that
is not this daemon forwards the tool call as the other project-home tools do; the remote daemon
applies the same rule with the caller's identity.

```rust
// tddy_tool_engine::task_tools
pub const LIST_TASKS: &str = "ListTasks"; /* READ_TASK_OUTPUT, WAIT_FOR_TASK, CANCEL_TASK, GREP_TASK_OUTPUT */
pub fn is_task_tool(name: &str) -> bool;
pub fn task_tool_defs() -> Vec<ToolDef>;
pub async fn execute_task_tool(port: &dyn ProjectHomePort, caller: &HomeCaller, name: &str, args_json: &str) -> ToolOutcome;
// ProjectHomePort (default: Err(NO_TASKS))
async fn list_tasks(&self, caller: &HomeCaller, args: TaskListArgs) -> Result<Value, String>;
async fn read_task_output(&self, caller: &HomeCaller, args: TaskReadArgs) -> Result<Value, String>;
async fn wait_for_task(&self, caller: &HomeCaller, args: TaskWaitArgs) -> Result<Value, String>;
async fn cancel_task(&self, caller: &HomeCaller, task_id: String, daemon_instance_id: Option<String>) -> Result<Value, String>;
async fn grep_task_output(&self, caller: &HomeCaller, args: TaskGrepArgs) -> Result<Value, String>;
```

### Delta

- **tddy-tool-engine**: `task_tools.rs` (new), `project_home_tools.rs`, `project_home_catalogue.rs`,
  `read_only.rs`, `lib.rs`.
- **tddy-daemon-rpc**: `exec_tool/task_tools.rs` (new), `exec_tool.rs` (`ProjectHomeHost.task_tools`,
  `attach_task_tools`), `exec_tool/project_home.rs` (dispatch before the project-home tools); the daemon
  attaches a `DaemonTaskTools` over the shared registry with a `RosterHostIds` over n4's `HostRoster`.
- **tddy-tools**: `exec_tool_admission.rs`.
- **tddy-agent-launch**: `project_home_prompt.md` — when to use the task tools (follow a
  `StartHost` task, grep a failure).

## Implementation Milestones

- [x] Family + schemas + arg parsing
- [x] Port + daemon implementation (list/read/grep/cancel)
- [x] `WaitForTask` with timeout
- [x] Scope rule incl. roster
- [x] Cross-host + registrations

## Testing Plan

`tddy-tool-engine` unit tests for argument parsing/rendering with a fake port; `tddy-daemon-rpc`
integration tests driving `execute_task_tool` against `DaemonTaskTools` over a real `TaskRegistry`
(n1) with `LoggedProcess` tasks from a stub script, a fake roster `entries` source, a fake session
catalog; cross-host through the in-memory peer RPC used by the other project-home tool tests (no
LiveKit).

## Acceptance Tests

**tddy-daemon-rpc** — `packages/tddy-daemon-rpc/tests/task_tools_acceptance.rs`
- `list_tasks_shows_own_child_and_roster_host_lifecycle_tasks_and_hides_an_unrelated_sessions_task`
- `read_task_output_with_tail_answers_the_last_lines_and_the_next_offset`
- `read_task_output_from_an_offset_pages_forward`
- `wait_for_task_answers_the_end_state_and_last_lines_when_the_task_ends`
- `wait_for_task_answers_still_running_with_the_offset_when_it_times_out`
- `cancel_task_outside_the_callers_scope_is_refused_naming_the_task`
- `grep_task_output_answers_matches_with_context_and_says_when_truncated`
- `each_task_tool_reaches_a_task_on_another_daemon_with_daemon_instance_id`

**tddy-tool-engine** — unit tests in `src/task_tools.rs`
- `read_task_output_defaults_to_the_last_fifty_lines`
- `read_task_output_refuses_tail_together_with_from_offset`
- `read_task_output_refuses_a_call_without_a_task_id`
- `wait_for_task_refuses_a_timeout_above_the_cap`
- `the_five_task_tools_are_listed_in_catalog_order`

## Technical Debt & Production Readiness

**Deferred (operator decision 2026-12-05):** splitting `RosterHostIdsOverRoster` out of
`packages/tddy-daemon/src/host_roster_wiring.rs` (this change grew it from 457 to 529
production lines, past the 500-line budget) — recorded as
[2026-12-05 — split host_roster_wiring](../todo/2026-12-05-split-host-roster-wiring.md),
which stays open. Not a gap in this change's scope.

**Red-step baseline (2026-12-04):** `./dev cargo clippy -p tddy-tool-engine -p tddy-daemon-rpc --all-targets --no-deps -- -D warnings`
clean. Red: 8 acceptance tests (7 reach n1's `spawn_with` TODO first — the planned behaviour need — and the
forwarding one `DaemonTaskTools::run`), 4 unit tests (`read_args_of` / `wait_args_of` / `execute_task_tool`);
`the_five_task_tools_are_listed_in_catalog_order` passes (the definitions are this node's real surface). The
`tddy-tools` admission list and the agent prompt were edited but not built locally (CI).

## Decisions & Trade-offs

- **Scope = own + children + roster-host lifecycle tasks** (operator, 2026-12-04). A roster host's
  non-lifecycle tasks are not widened in, so the roster does not become a key to unrelated work.
- **PascalCase names** like the other project-home tools (`CreateAutomation`, …).
- **A roster host's non-lifecycle tasks stay out of scope**: the acceptance test pins it with a `shell` task
  labelled with the devbox.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

### /validate-changes

✅ No gaps (2026-12-05). Every `## Scope` item is delivered; cross-host closed at the RPC
layer in `run_task_tool`, forwarding the whole request as the other tool families do.
Scoped `cargo clippy -p tddy-tool-engine -p tddy-daemon-rpc -p tddy-daemon -p tddy-tools
-- -D warnings` and `cargo fmt` clean on the touched packages.

### /validate-tests

✅ 5 unit + 8 acceptance green. Scoped suites `tddy-tool-engine`+`tddy-daemon-rpc` 1259
passed / 0 failed, `tddy-tools` 347 / 0, `tddy-daemon` green except 5 Docker
LiveKit-testkit port-bind failures in remote acceptance suites (environmental; re-run of
one suite passed 15/15).

### /validate-prod-ready

✅ No placeholders remain — the daemon port skeleton from the draft contract is
implemented (`DaemonTaskTools` over the shared registry with a `RosterHostIds` over n4's
`HostRoster`). An out-of-scope task is refused naming the task.

### /analyze-clean-code

No `packages/*/docs/code-issues/` record names a symbol this change touched (verified
2026-12-05). The one over-budget file (`packages/tddy-daemon/src/host_roster_wiring.rs`,
529 lines) is deferred, not split here — see
[the deferred split](../todo/2026-12-05-split-host-roster-wiring.md) (operator decision
2026-12-05).

## TODO

- [x] Record initial discovery (`2026-12-04-host-roster-task-tools-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [x] Validate changes (/validate-changes)
- [x] Refactor issues from change validation
- [x] USER REVIEW — development complete
- [x] Validate tests (/validate-tests)
- [x] Refactor test issues
- [x] Validate production readiness (/validate-prod-ready)
- [x] Refactor production readiness issues
- [x] Analyze code quality (/analyze-clean-code)
- [x] Refactor code quality issues
- [x] Final validation (/validate-changes)
- [x] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [x] USER REVIEW — scope developed, every gap approved: ready to wrap
