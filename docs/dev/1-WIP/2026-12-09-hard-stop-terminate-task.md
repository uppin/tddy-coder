# Changeset: a session stop SIGKILLs an agent that ignores SIGTERM, as a termination task

**Date**: 2026-12-09
**Status**: 🚧 In Progress
**Type**: Bug fix
**Complexity**: 5 — several crates (`tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-kernel`, `tddy-daemon-rpc`, `tddy-cli-sessions`, `tddy-service`, `tddy-session-web`), a proto change, concurrency and ordering semantics (grace, cancel-as-kill, start-time identity), a spawned-process seam
**Base**: `master`

## Initial Discovery

[2026-12-09-hard-stop-terminate-task-initial-discovery.md](./2026-12-09-hard-stop-terminate-task-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| [2026-11-22-coder-target-stop-reads-exit-code-1.md](../todo/2026-11-22-coder-target-stop-reads-exit-code-1.md) | ✅ **RESOLVED HERE** (operator, 2026-12-09). The termination task marks the session's main as stopped by the daemon before it signals, and `main_exit.rs` reads that mark, so a direct `coder ssh` main that exits 1 on SIGTERM is logged as stopped, not failed. Covered by a unit test on the classification. |
| [2026-08-03-tddy-supervisor-deliberate-gaps-and-follow-ups.md](../todo/2026-08-03-tddy-supervisor-deliberate-gaps-and-follow-ups.md) | ⚠ **During.** On a supervised host a direct `kill` EPERMs and TERM/KILL map onto `stop_session`, which has its own group escalation (`shutdown_grace_secs`). The termination task keeps that mapping: a supervisor-brokered child is stopped by one `stop_session`, and the task waits for its end within the grace. It does not add capture there (see the future-enhancement todo this node writes). |
| `packages/tddy-pty/docs/code-issues/oversized-file-runtime.md` (529 > 500) | — **Unrelated by design.** The PTY cancel branch (`runtime.rs:221-226`) is not edited: the termination task ends the agent *before* any path cancels its PTY task, so the cancel finds the child already gone. |
| `packages/tddy-pty/docs/code-issues/complexity-runtime-spawn-child-and-pump.md` | — Unrelated, same reason. |
| `packages/tddy-session-lifecycle/docs/code-issues/complexity-daemon-rpc-handler-handle-rpc.md` | — Unrelated: no RPC is added to the session-lifecycle dispatcher; `SignalSession` keeps its route. |
| `tddy-daemon-kernel/src/config.rs` (1783 lines, no code-issue record) | ⚠ **During.** This node adds one `session_stop` block. It adds the struct in its own module (`config/session_stop.rs` or `session_stop_config.rs`) and only the field + default to `config.rs`, so the file grows by ~4 lines. |

## Affected Packages

- [`tddy-agent-launch`](../../../packages/tddy-agent-launch/README.md) — the termination task, the stop target, `terminate_session_dir`, `tmux_agent_end` grace.
- [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/README.md) — Close (`end_main`, `ENDED_WITHIN`), Delete (`forget_session_state` ordering).
- [`tddy-daemon-kernel`](../../../packages/tddy-daemon-kernel/README.md) — `DaemonConfig.session_stop`, the forwarded-call deadline for `SignalSession`.
- [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/README.md) — the `TerminateSession` tool's answer, project delete's stop.
- [`tddy-cli-sessions`](../../../packages/tddy-cli-sessions/README.md) — the "stopped by the daemon" mark and its main-exit classification.
- [`tddy-service`](../../../packages/tddy-service/README.md) — `SignalSessionResponse.task_id`, `.outcome`, `enum StopOutcome`.
- [`tddy-session-web`](../../../packages/tddy-session-web/README.md) — Terminate shows its pending state until the stop answers.

## Related Feature Documentation

- [PRD-2026-12-09-hard-stop-terminate-task.md](../../ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-terminate-task.md)
- [Long-running background tasks](../../ft/daemon/background-tasks.md)
- The 2026-12-06 post-mortem and its review, open as #1167 (`docs/dev/todo/2026-12-06-frozen-cursor-session-sigterm-ignored.md`, `…-postmortem-review.md` on branch `docs/frozen-cursor-postmortems-2026-12-06`)

## Summary

On 2026-12-06 a frozen cursor-agent ignored three SIGTERMs over almost three minutes. The operator had to SIGKILL it from Activity Monitor. Today the web Terminate button and the `TerminateSession` tool send one SIGTERM to the agent pid and never follow up. Close and Delete cancel the PTY task, which sends SIGTERM and SIGKILL back to back, so no agent gets time to shut down cleanly. No path signals the process group.

After this change, **every per-session stop runs as a kept tddy task of kind `terminate_session`**. The task:

1. sends SIGTERM to the agent root;
2. waits up to `session_stop.grace_secs` (default **30**, daemon YAML) for it to exit, checking the pid still names the process that started when the agent did;
3. if it is still there, SIGKILLs it and, when the agent leads its own process group, that group;
4. returns once the agent is gone.

The stop RPC **blocks until the agent is dead**, and answers with the task id and how the agent ended. **Cancelling the task means "SIGKILL now".** SIGINT stays a single signal.

## Responsibility

- **The termination task** (`tddy-agent-launch/src/terminate_task.rs`): `TERMINATE_TASK_KIND = "terminate_session"`, the `TerminateAgent` `TaskBody`, `StopCause` (`Terminate`, `Close`, `Delete`, `ProjectDelete`) carried as the task label `stop_cause`, and a line log of each step: SIGTERM sent, exited after N ms / grace elapsed, SIGKILL sent to pid / group, gone.
- **The stop target** (`tddy-agent-launch/src/stop_target.rs`): what the task signals, resolved from what the daemon holds. It is the main PTY child, the process tab's child, the sandbox runner, the local tmux pane pid (after `tmux kill-session`), or a direct ssh/coder client. Each is identified by **pid + start time**, so a reused pid is never signalled. Group kill applies only when `getpgid(pid) == pid` and that group is not the daemon's own.
- **`TerminationOutcome`** (`ExitedOnSigterm { after }`, `KilledAfterGrace { grace }`, `KilledOnCancel`, `AlreadyGone`), mapped to the proto's `StopOutcome`.
- **Routing every stop through the task**:
  - `terminate_session_dir` for SIGTERM and SIGKILL. SIGKILL is a task with zero grace.
  - Close's `end_main`.
  - Delete, before `forget_session_state` cancels anything.
  - Project delete (`project_sessions.rs`, which switches from `signal_session_dir` to `terminate_session_dir`).
  - The `TerminateSession` tool, which answers with `task_id` and `outcome`.
  - `tmux_agent_end`, whose `AGENT_END_GRACE` becomes the configured grace.
- **`DaemonConfig.session_stop: SessionStopConfig { grace_secs }`**, default 30, in its own module.
- **Forwarded `SignalSession`**: a call forwarded to another daemon gets a deadline of `grace + slack`, not the 30 s `PEER_FORWARD_TIMEOUT`.
- **Close's `ENDED_WITHIN`** covers the grace (it is checked after `end_main` returns, so it only bounds the tabs).
- **Proto**: `SignalSessionResponse.task_id = 3`, `.outcome = 4`, `enum StopOutcome { STOP_OUTCOME_UNSPECIFIED, EXITED_ON_SIGTERM, KILLED_AFTER_GRACE, KILLED_ON_CANCEL, ALREADY_GONE }`.
- **The "stopped by the daemon" mark**: `CliSessionManager` records that the daemon is ending the session's main, and `main_exit.rs` classifies that main's exit as stopped, whatever its status. This closes the coder-target todo.
- **Web**: `handleTerminate` keeps the row in a "Terminating…" state until the RPC answers, and the call is made with a timeout that covers the grace.
- **A future-enhancement todo** for capture of supervisor-brokered children (see Prerequisites).

## Boundaries

This node does **not**:
- capture diagnostics before the SIGKILL (n2 inserts that step into this node's task);
- change daemon shutdown or Desktop quit (n3, n5);
- watch running sessions for a freeze (n4);
- change remote tmux sessions: they **detach**, they are not terminated (operator, 2026-12-09);
- edit the PTY runtime's cancel branch;
- add an RPC: `SignalSession` keeps its request shape.

## Placement

**Streak:** `#hard-stop`, n1 of 5.
**Unit:** stack `terminate-task`, position 1 of 5 (**n1** · n2 · n3 · n4 · n5).
**Base:** `master`.
**Why stacked:** it is the stack root. n2 inserts its capture into this node's task, and n3 issues this node's tasks at shutdown.

## Dependencies

None. This is the root of the stack.

## Draft PR contract

The first push publishes:

- the surface below, with `// TODO(terminate-task): implement` bodies:
  - `terminate_task.rs` (`TERMINATE_TASK_KIND`, `StopCause`, `TerminationOutcome`, `TerminateAgent`, `spawn_termination(...) -> Arc<TaskHandle>`);
  - `stop_target.rs` (`StopTarget`, `StopTarget::resolve`, `group_to_kill`);
  - `SessionStopConfig` and its `DaemonConfig` field;
  - the proto fields and enum, generated;
  - the "stopped by the daemon" mark on `CliSessionManager`;
- the failing tests listed below.

## Green wave

**Wave:** 1 of 3.
**Greenable independently:** yes. Every test uses its own stub agents (`trap '' TERM`, `trap 'exit 0' TERM`) and an in-process daemon with a short configured grace.
**Concurrent with:** nothing in the streak (n2 and n3 need this node's task).
**Blocks:** n2 (the capture step sits inside this task), n3 (shutdown issues these tasks).

The streak's real edges (behaviour needs marked `⇒`):

    n1 ⇒ n2 ⇒ n4      n1 ⇒ n3 ⇒ n5      (flattened: n1 · n2 · n3 · n4 · n5)

## Scope

- [ ] The termination task: SIGTERM, configured grace, SIGKILL pid + own group, start-time identity, kept, logged.
- [ ] Cancelling the termination task SIGKILLs at once.
- [ ] Terminate (web), `SignalSession` SIGTERM/SIGKILL, `TerminateSession` tool, Close, Delete, project delete and local tmux end all go through it.
- [ ] The stop blocks until the agent is gone and answers `task_id` + `outcome`, including when forwarded to another daemon.
- [ ] `session_stop.grace_secs`, default 30.
- [ ] A direct coder/ssh main stopped by the daemon is logged as stopped (closes the 2026-11-22 todo).
- [ ] Web Terminate shows "Terminating…" until the answer.
- [ ] Future-enhancement todo: capture for supervisor-brokered children.

## Technical Changes

### State A

- `SignalSession` → `terminate_session_dir`:
  - a tmux run: `end_tmux_run` (5 s grace, pid only);
  - anything else: `signal_held_session` → `deliver_signal`, which sends one `kill` and returns.
- `TerminateSession` tool: the same path, SIGTERM.
- Close `end_main`: the same path. Afterwards `stop_what_holds_the_worktree` cancels the PTY task (TERM+KILL back to back, `tddy-pty/src/runtime.rs:221-226`), and `survivors_of` is polled for 10 s.
- Delete: it ends a tmux run with a 5 s grace, then `forget_session_state` cancels the PTY task (immediate KILL). The recorded pid is never signalled.
- Project delete: `signal_session_dir` SIGTERM.
- No path signals the process group. Eight separate escalation helpers exist (discovery § 3).
- A non-tmux target main's exit is classified by its transport's exit status.

### State B

- Every stop listed above spawns one `terminate_session` task, kept for 24 h with a line log, carrying `session_id` and `stop_cause`, and awaits its terminal status.
- An agent that honours SIGTERM answers `EXITED_ON_SIGTERM` as soon as it is gone.
- One that does not is SIGKILLed (pid, and its group when it leads one) after the grace, and answers `KILLED_AFTER_GRACE`.
- `CancelTask` on it SIGKILLs at once and answers `KILLED_ON_CANCEL`.
- A forwarded call waits for the grace plus slack.

### Delta

Per the Responsibility section.

## Implementation Milestones

- [ ] `StopTarget::resolve` returns the right target for a PTY main, a process tab, a sandbox runner, a local tmux pane and a direct ssh client, each with its start time.
- [ ] `group_to_kill` is `Some` only for an agent that leads a group other than the daemon's.
- [ ] `TerminateAgent` passes the outcome tests below, using the tokio clock where the test drives time.
- [ ] Every stop path calls `spawn_termination` and awaits it. The PTY cancel happens after the task ends.
- [ ] `SignalSessionResponse` carries `task_id` and `outcome`, and the tool answers both.
- [ ] The forwarded-call deadline is derived from `session_stop.grace_secs`.
- [ ] `main_exit.rs` reads the daemon-stopped mark.
- [ ] Web pending state.

## Testing Plan

- **Integration, primary** (real processes, in-process daemon, grace configured to 1–2 s):
  - `tddy-daemon-rpc/tests/terminate_session_acceptance.rs` (extends the file that pins today's single SIGTERM);
  - `tddy-session-lifecycle/tests/close_session.rs` and `delete_session.rs`, reusing `AgentTemperament::IgnoresHangupAndTerminationAndNeverReadsItsPane` and the `held_agents.rs` stubs.
- **Readiness through piped stdout lines, no sleeps** (`tests-no-hard-coded-sleeps`). A stub prints `ready` once its trap is installed.
- **Unit**: `stop_target.rs` (group rule), `terminate_task.rs` (outcome mapping under a paused clock), the `session_stop` config default and YAML, `main_exit.rs` classification, the forwarded-call deadline.
- **Web**: one Cypress component spec (`mountWithRpc` + `anInMemoryRpcBackend`, a backend whose `signalSession` answers only when the test releases it).

## Acceptance Tests

| Test | File |
|---|---|
| `terminate_kills_an_agent_that_ignores_sigterm_once_the_grace_has_passed` | `packages/tddy-daemon-rpc/tests/terminate_session_acceptance.rs` |
| `terminate_answers_as_soon_as_an_agent_that_honours_sigterm_has_exited` | same |
| `terminate_kills_every_process_in_the_agents_own_group` | same |
| `terminate_runs_as_a_kept_terminate_session_task_whose_log_names_each_step` | same |
| `cancelling_a_termination_task_kills_the_agent_at_once` | same |
| `close_kills_a_main_that_ignores_sigterm_after_the_grace` | `packages/tddy-session-lifecycle/tests/close_session.rs` |
| `delete_gives_the_main_its_grace_before_anything_is_cancelled` | `packages/tddy-session-lifecycle/tests/delete_session.rs` |
| `the_terminate_tool_answers_the_task_and_how_the_agent_ended` | `packages/tddy-daemon-rpc/tests/project_home_lifecycle_tools_acceptance.rs` |
| `the terminate button reads Terminating… until the stop answers` | `packages/tddy-session-web/cypress/component/SessionTerminatePending.cy.tsx` |

Unit tests:

| Test | File |
|---|---|
| a group is killed only when the agent leads it and it is not the daemon's | `packages/tddy-agent-launch/src/stop_target.rs` |
| a pid whose start time changed is never signalled | same |
| each way the agent ends maps to its outcome | `packages/tddy-agent-launch/src/terminate_task.rs` |
| `session_stop.grace_secs` defaults to 30 and reads from YAML | `packages/tddy-daemon-kernel/src/session_stop_config.rs` |
| a forwarded SignalSession waits for the grace plus slack | `packages/tddy-daemon-kernel/src/peer_forwarding.rs` |
| a main the daemon is stopping is logged as stopped, whatever its exit status | `packages/tddy-cli-sessions/src/cli_session_manager/main_exit.rs` |

## Technical Debt & Production Readiness

## Decisions & Trade-offs

These are the operator's decisions, made on 2026-12-09:

- **Every per-session stop escalates.** That covers Terminate, the TerminateSession tool, Close, Delete and PTY cancel. SIGINT stays a single signal.
- **The grace is 30 s**, configurable in daemon YAML.
- **The stop blocks until the agent is dead.**
- **Each termination is a tddy task.**
- **Remote tmux sessions detach and are not terminated.** Local sessions and direct ssh/coder runs terminate.
- **n1 claims the 2026-11-22 coder-target todo.**

Planner choices, approved by the operator with the pass-1 drafts on 2026-12-09:

- **Cancel means SIGKILL now.** This is what n5's Force quit uses.
- **The group is killed only on escalation.** SIGTERM goes to the root alone, as today, so a well-behaved agent shuts its own children down.
- **The group is killed only when the agent leads it.** `portable_pty` makes the PTY child a session and group leader. A target that does not lead a group, such as a `setpriv` front that has already exec'd, is still the pid. That pid stays the group leader, so the rule holds.
- **The task is kept for 24 h.** The termination log is the first place a freeze investigation looks.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

## TODO

- [x] Record initial discovery (`2026-12-09-hard-stop-terminate-task-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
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
