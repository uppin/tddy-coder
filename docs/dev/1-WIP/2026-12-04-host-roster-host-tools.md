# Changeset: orchestrator host tools list, add, remove, start, stop and reschedule roster hosts

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — more than one crate (tddy-tool-engine, tddy-daemon-rpc, tddy-tools, tddy-agent-launch), cross-host forwarding, a removal from an existing tool's output
**Streak**: `#host-roster` 9/10 — `feature/host-roster/host-tools`
**PR**: [#1128](https://github.com/uppin/tddy-coder/pull/1128) (draft)

## Initial Discovery

[2026-12-04-host-roster-host-tools-initial-discovery.md](./2026-12-04-host-roster-host-tools-initial-discovery.md)
— Exploration 3 § 1 (worktree_disk) and § 4 (tools) are the State A sources.

## Prerequisites

| Entry | Verdict |
|---|---|
| [oversized-file-server.md](../../../packages/tddy-tools/docs/code-issues/oversized-file-server.md) | **Reference.** Registration in `exec_tool_admission.rs`; `server.rs` untouched. |

## Affected Packages

- **tddy-tool-engine**: new `host_tools.rs`; `ProjectHomePort` methods, catalogue, read-only list; the `work_queue_status` description
- **tddy-daemon-rpc**: `exec_tool/host_tools.rs` (port implementation), dispatch, fakes; removal in `exec_tool/work_queue_tools/{worktree_disk.rs, queue_legs.rs}`
- **tddy-tools**: `exec_tool_admission.rs`
- **tddy-agent-launch**: `project_home_prompt.md`

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-tools.md](../../ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-tools.md)
- [docs/ft/coder/pr-stacking.md](../../ft/coder/pr-stacking.md) — `work_queue_status` output

## Summary

Six project-home tools over the roster (n4) and the lifecycle RPCs (n3, n7): `ListHosts`, `AddHost`,
`RemoveHost`, `StartHost`, `StopHost`, `ScheduleHostShutdown`. Unsupported or inapplicable
operations are refused with the provider's reason. `work_queue_status` stops carrying `worktree_disk`.

## Responsibility

- `tddy_tool_engine::host_tools` — names (`LIST_HOSTS`, `ADD_HOST`, `REMOVE_HOST`, `START_HOST`,
  `STOP_HOST`, `SCHEDULE_HOST_SHUTDOWN`, `HOST_TOOL_NAMES`), `is_host_tool`, `host_tool_defs()`,
  `execute_host_tool`, `ScheduleShutdownArgs` (exactly one of `at_unix_ms`, `extend_by_ms`,
  `cancel`), `NO_HOSTS`, `NOT_ON_ROSTER`.
- trait `HostToolPort` (standalone, defaults `NO_HOSTS`, as n5's `TaskToolPort`), `ScheduleShutdown`,
  `schedule_args_of`, `not_on_roster(host_id)`.
- `tddy_daemon_rpc::exec_tool::host_tools::DaemonHostTools` (per caller: roster, lifecycle resolver, registry,
  `RosterCaller`) and `run_host_tool`; `tddy-daemon-rpc` gains the `tddy-host-roster` dependency; operations through the
  lifecycle resolver / RPCs (routed to the host's parent daemon); refusals.
- Removal of `worktree_disk` from `work_queue_status` (Rust + description); `worktree_disk.rs`
  deleted with its tests.
- Registration (catalogue; `ListHosts` read-only, the rest not), admission, prompt.

## Boundaries

- No change to the roster (n4), lifecycle providers (n3, n6, n7) or task tools (n5).
- The web work-item disk cell is n10's to remove.
- Does not touch the `WorktreeSizeCalculator` or `StreamWorktreeStats` (still used by the worktree UI).

## Placement

**Streak:** `#host-roster` — n9 of 10
**Unit:** stack `task-log` — position 9 of 10 (n1 · … · n8 · **n9** · n10)
**Base:** `feature/host-roster/host-activities` (n8)
**Why stacked:** behaviour on n4's roster, n5's task tools and n1's registry; surfaces of n3 and n7. Above n8 only because the stack is a line.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n4` host-roster (#1123) | `HostRoster::{view, add, remove}`, `RosterHostView`, `RosterError` | `ListHosts`/`AddHost`/`RemoveHost`; the on-roster check; tests use the real roster | change the roster or its RPCs |
| `n3` coder-lifecycle (#1122) | `HostLifecycleResolver`, `start`/`stop`, `HostLifecycleError` (reasons), `StartedTask` | `StartHost`/`StopHost` | implement a provider |
| `n7` coder-schedule (#1126) | `set_shutdown`/`extend_shutdown`/`cancel_shutdown` on Coder (+ RPCs) | `ScheduleHostShutdown` | implement scheduling |
| `n5` task-tools (#1124) | `ReadTaskOutput`/`WaitForTask` over the `{task_id, daemon_instance_id}` `StartHost` answers | the start acceptance test reads the started task through `ReadTaskOutput` (behaviour need) | change the task tools |
| `n1` task-log (#1120) | the real `TaskRegistry` and `TaskLog` the started task lives in | tests read the task's log | change tasks |

## Draft PR contract

First push: the `host_tools` family (names, schemas, args, dispatch), the six port methods (default
`NO_HOSTS`), `DaemonHostTools` skeleton (`// TODO(host-tools): implement`), registrations, the
`worktree_disk` removal test, and the failing tests below.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** after n4 and n5 are green (tests run on the real roster store and read
the started task with `ReadTaskOutput`). Lifecycle is a fake resolver (surface on n3/n7).
**Concurrent with:** n7, n8, n10
**Blocks:** nothing

    n1 ⇒ n3, n4, n5, n6, n8, n9      n1 → n2
    n3 ⇒ n7                          n3 → n4, n6, n8, n9, n10
    n4 ⇒ n8, n9                      n4 → n5, n10
    n5 ⇒ n9      n7 → n9, n10      n2 → n10

## Scope

- [ ] Tool family + args + rendering
- [ ] Port + daemon implementation; on-roster check; refusals with reasons
- [ ] Cross-host (the host's parent daemon) for lifecycle operations
- [ ] `worktree_disk` removed from `work_queue_status`
- [ ] Registrations + prompt

## Technical Changes

### State A

`work_queue_status` merges `nodes[].worktree_disk` in `queue_legs.rs::status_through_inbox` from
`worktree_disk::worktree_disk_by_node` (`tddy-daemon-rpc/src/exec_tool/work_queue_tools/`). Tool
families as in n5.

### State B

| Tool | Arguments | Answers |
|---|---|---|
| `ListHosts` | — | `hosts[]: {host_id, label, kind, origin, via_session_ids, reachable, unreachable_reason?, power, shutdown_at_unix_ms?, operations[], running_task?, disk?}` |
| `AddHost` | `host_id` | the entry |
| `RemoveHost` | `host_id` | `{removed}` |
| `StartHost` / `StopHost` | `host_id` | `{task_id, daemon_instance_id, state}` — "follow it with ReadTaskOutput / WaitForTask" |
| `ScheduleHostShutdown` | `host_id` + one of `at_unix_ms` / `extend_by_ms` / `cancel: true` | `{state}` |

`operations[]` lists the advertised names (`start`, `stop`, `set_shutdown`, `extend_shutdown`,
`cancel_shutdown`). Refusals: `NOT_ON_ROSTER` = "<host_id> is not on this session's hosts roster";
an `Unsupported`/`NotApplicable` error's reason verbatim ("SSH hosts have no lifecycle", "the
workspace is not running").

### Delta

- **tddy-tool-engine**: `host_tools.rs` (new), `project_home_tools.rs`, `project_home_catalogue.rs`,
  `read_only.rs`, `work_queue_tools` description of `work_queue_status`.
- **tddy-daemon-rpc**: `exec_tool/host_tools.rs` (new), `project_home.rs` dispatch, fakes;
  `work_queue_tools/worktree_disk.rs` deleted, `queue_legs.rs` merge removed.
- **tddy-tools**: `exec_tool_admission.rs`. **tddy-agent-launch**: prompt.

## Implementation Milestones

- [ ] Family + args
- [ ] List/add/remove over the roster
- [ ] Start/stop/schedule over the resolver
- [ ] `worktree_disk` removal
- [ ] Registrations + prompt

## Testing Plan

`tddy-daemon-rpc` integration tests driving `execute_host_tool` against `DaemonHostTools` over a real
`HostRoster` (n4, tempdir) with a fake `HostLifecycleResolver` (Coder-like, SSH-like, VM-like fakes)
and a real `TaskRegistry`; cross-host via the in-memory peer RPC used by other project-home tool tests.

## Acceptance Tests

**tddy-daemon-rpc** — `packages/tddy-daemon-rpc/tests/host_tools_acceptance.rs`
- `list_hosts_answers_the_roster_with_state_schedule_operations_and_disk_per_host`
- `add_host_adds_a_known_host_and_refuses_an_unknown_id_naming_it`
- `remove_host_removes_an_automatic_entry_too`
- `start_host_on_a_coder_host_answers_a_task_id_readable_with_read_task_output`
- `start_host_on_an_ssh_host_is_refused_with_the_reason`
- `schedule_host_shutdown_with_extend_by_answers_the_new_deadline`
- `schedule_host_shutdown_on_a_vm_host_is_refused_with_the_reason`
- `a_host_not_on_the_callers_roster_is_refused`

(No separate red test for the `worktree_disk` removal — approved 2026-12-04: its presence is pinned only by the
unit tests inside `work_queue_tools/worktree_disk.rs`, which green deletes with the file; driving
`work_queue_status` end to end needs the heavy queue harness. Green verifies the removal.)

**tddy-tool-engine** — unit tests in `src/host_tools.rs`
- `schedule_host_shutdown_takes_exactly_one_change`
- `the_six_host_tools_are_listed_in_catalog_order`

## Technical Debt & Production Readiness

_(populated during development)_

**Red-step baseline (2026-12-04):** `./dev cargo clippy -p tddy-tool-engine -p tddy-daemon-rpc --all-targets --no-deps -- -D warnings`
clean. Red: 8 acceptance tests and 1 unit test at `TODO(host-tools)`; the catalog-order unit test passes.

## Decisions & Trade-offs

- **One `ScheduleHostShutdown` tool** with exactly one of three arguments, rather than three tools —
  the item named set / extend / cancel as variants of one operation.
- **Host free disk only** (operator): `ListHosts` carries host disk; per-worktree sizes leave the tool output.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-04-host-roster-host-tools-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
