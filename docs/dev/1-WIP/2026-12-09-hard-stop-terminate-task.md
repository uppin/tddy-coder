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
| `tddy-daemon-kernel/src/config.rs` (1783 lines, no code-issue record) | ⚠ **During.** This node adds one `session_stop` block. It adds the struct in its own module (`config/session_stop.rs`) and only the field + default to `config.rs`, so the file grows by about a dozen lines (field, doc, default, re-export). |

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

## Green steps

For the implementer, in order. Each step names the tests it turns green. Run them scoped (`./test -p <pkg> -- <name>`). Build `tddy-tools-cli` first in a fresh worktree.

1. **`SessionStopConfig::stop_answer_deadline`** (`tddy-daemon-kernel/src/config/session_stop.rs`): `self.grace() + STOP_ANSWER_SLACK`. Turns green `a_stops_answer_is_waited_for_the_grace_plus_the_slack`.
2. **`group_to_kill`** (`tddy-agent-launch/src/stop_target.rs`): `Some(agent_pgid)` when `agent_pgid == agent_pid as i32 && agent_pgid != daemon_pgid`, otherwise `None`. Turns green the three `stop_target` group tests.
3. **`StopTarget::is_running`**:
   - for `Process`, `tddy_cli_sessions::process_start::process_start(pid) == Some(start)`;
   - for `ProcessTab`, whether `cli` still holds the session's tab child.
   - Turns green the two start-time tests.
4. **`TerminationOutcome::to_proto`**: a one-to-one match onto `StopOutcome`. Turns green `each_way_an_agent_ends_maps_to_its_stop_outcome`.
5. **`StopTarget::resolve`**:
   - reads, in the order `terminate_session_dir` already dispatches: the process tab, then the local tmux run (pane pid plus its roster `START_PROPERTY` → `TmuxPane`), then the sandbox runner, then the PTY main child (`PtyMain`);
   - takes each pid's start with `process_start`;
   - returns `None` when nothing is held.
   - The PTY child's pid is already what `signal_held_session` reads. Keep that lookup, and do not add a second one.
6. **`TerminateAgent::run`**:
   - `ctx.log()` each step: "SIGTERM <pid>", "waiting <grace>s", then "exited after <n>ms" or "grace ran out; SIGKILL <pid> and group <pgid>";
   - send SIGTERM through `deliver_signal`, or for `TmuxPane` kill the tmux session first the way `tmux_agent_end.rs` does;
   - then `tokio::select!` over `ctx.cancel_token().cancelled()` and a poll of `target.is_running` until the grace deadline;
   - poll interval 50 ms, which is the process probe and not a test sleep;
   - on cancel or grace expiry, SIGKILL the pid if it `is_running`, plus `killpg(group_to_kill(pid, getpgid(pid), getpgid(0)))`;
   - `ctx.set_result(json!({"outcome": outcome.to_proto().as_str_name()}))` and return `TaskStatus::Completed`.
   - **Never write the pid into `pid_slot`.**
   - Fold `tmux_agent_end.rs`'s escalation into this step instead of keeping it as a ninth helper (discovery § 3).
7. **`spawn_termination` / `termination_outcome`**:
   - `registry.spawn_with(Box::new(body), TaskSpec { kind: TERMINATE_TASK_KIND, session_id, labels: {LABEL_STOP_CAUSE: cause.label()}, retention: Retention::Kept, with_log: true, .. })`;
   - `termination_outcome` awaits `status_watch()` until terminal and parses `result_json`.
8. **Before signalling, mark the main as stopping**:
   - `CliSessionManager::mark_main_stopping` sets a flag on the held main;
   - `exit_is_a_failure(status, stopped_by_daemon)` returns `false` whenever `stopped_by_daemon`, and otherwise keeps today's rule;
   - the main-exit classifier reads the flag.
   - Turns green the two `main_exit` tests, and closes the 2026-11-22 coder exit-1 todo; delete that todo file at wrap.
9. **`terminate_session_dir`** (`svc_signal_delete_session.rs:80`):
   - resolve the target;
   - if it is `None`, answer `ALREADY_GONE` (keep today's "has ended" error for the tool's existing test);
   - otherwise `mark_main_stopping`, `spawn_termination(.., StopCause::Terminate, ..)`, await `termination_outcome`;
   - answer `SignalSessionResponse { ok, message, task_id, outcome }`, and remove the `TODO(terminate-task)` there.
   - Grace: `config.session_stop.grace()`.
   - SIGKILL requested by the caller: spawn with a zero grace.
   - The `TerminateSession` tool (`tddy-tool-engine/src/project_home_terminate.rs`) puts `task_id` and `outcome` (`as_str_name`) in its JSON.
   - Turns green the five `terminate_session_acceptance.rs` tests and `signal_session_sigterm_answers_the_termination_task_once_the_agent_is_killed`.
10. **Forwarded stops**: a `SignalSession` or `TerminateSession` forwarded to the codebase host uses `config.session_stop.stop_answer_deadline()` instead of `PEER_FORWARD_TIMEOUT` (`tddy-daemon-kernel/src/peer_forwarding.rs:106`), for those two calls only. `terminate_stops_a_session_on_another_host` must stay green.
11. **Close** (`close_tabs.rs:44` `end_main`): stop through step 9's path with `StopCause::Close`, and only then run `stop_what_holds_the_worktree` (`:124`). The PTY cancel now finds a dead child. Turns green `close_kills_a_main_that_ignores_sigterm_after_the_grace`.
12. **Delete** (`svc_signal_delete_session.rs`): run the termination with `StopCause::Delete` before `forget_session_state` (`:325`) cancels anything. Turns green `delete_gives_the_main_its_grace_before_anything_is_cancelled`.
13. **Project delete** (`tddy-daemon-rpc/src/project/project_sessions.rs:66`): `StopCause::ProjectDelete`, awaiting each session's task. Run them concurrently so N frozen agents cost one grace, not N.
14. **Web**:
    - the inspector's Terminate button (`tddy-session-web`) holds a pending state while `signalSession` is in flight: text "Terminating…", `disabled`;
    - it clears when the call answers;
    - the call's client deadline is the stop-answer deadline, not the default unary timeout.
    - Turns green `SessionTerminatePending.cy.tsx` (run it unsandboxed).
15. **Gates**:
    - `cargo clippy -p tddy-daemon-kernel -p tddy-agent-launch -p tddy-cli-sessions -p tddy-session-lifecycle -p tddy-daemon-rpc -p tddy-tool-engine -- -D warnings` under `./dev`;
    - `cargo fmt`;
    - `./test` scoped to those packages;
    - commit `schema-manifest.json` if the build rewrote it.

## Testing Plan

- **Integration, primary** (real processes, in-process daemon, grace configured to 1–2 s):
  - `tddy-daemon-rpc/tests/terminate_session_acceptance.rs` (extends the file that pins today's single SIGTERM);
  - `tddy-session-lifecycle/tests/close_session.rs` and `delete_session_escalation.rs`, reusing `AgentTemperament::IgnoresHangupAndTerminationAndNeverReadsItsPane` and the `held_agents.rs` stubs.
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
| `delete_gives_the_main_its_grace_before_anything_is_cancelled` | `packages/tddy-session-lifecycle/tests/delete_session_escalation.rs` |
| `signal_session_sigterm_answers_the_termination_task_once_the_agent_is_killed` | same |
| `the terminate button reads Terminating… until the stop answers` | `packages/tddy-session-web/cypress/component/SessionTerminatePending.cy.tsx` |

Every `terminate_session_acceptance.rs` test stops the session through the `TerminateSession` tool and reads `task_id` and `outcome` from its JSON answer, so the tool's answer is pinned there and not by a separate test.

Unit tests:

| Test | File |
|---|---|
| a group is killed only when the agent leads it and it is not the daemon's | `packages/tddy-agent-launch/src/stop_target.rs` |
| a pid whose start time changed is never signalled | same |
| each way the agent ends maps to its outcome | `packages/tddy-agent-launch/src/terminate_task.rs` |
| `session_stop.grace_secs` defaults to 30 and reads from YAML | `packages/tddy-daemon-kernel/src/config/session_stop.rs` |
| a stop's answer is waited for the grace plus the slack (`stop_answer_deadline`, which a forwarded `SignalSession`/`TerminateSession` uses) | `packages/tddy-daemon-kernel/src/config/session_stop.rs` |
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

**Red state, 2026-12-09.** These runs are scoped to the touched packages. Every new test fails because n1's implementation is missing: a `todo!()` panic, or an assertion on the answer or task that is not there yet. Every existing test in the same targets still passes.

| Target | New, failing | Existing, passing |
|---|---|---|
| `tddy-daemon-kernel --lib config::session_stop` | 1 (`stop_answer_deadline`) | 2 (the grace's default and YAML; their surface is real config) |
| `tddy-agent-launch --lib stop_target terminate_task` | 6 | 1 (`every_stop_cause_has_its_own_label`; the labels are surface) |
| `tddy-cli-sessions --lib main_exit` | 2 | 3 |
| `tddy-daemon-rpc --test terminate_session_acceptance` | 5 (outcome empty, no task) | 4 |
| `tddy-session-lifecycle --test delete_session_escalation` | 2 (no outcome; no `terminate_session` task) | — |
| `tddy-session-lifecycle --test close_session` | 1 (no `terminate_session` task) | 65 |
| `SessionTerminatePending.cy.tsx` | 1 (button reads `Terminate`, not `Terminating…`) | — |

Scoped clippy (`-p tddy-daemon-kernel -p tddy-agent-launch -p tddy-cli-sessions -p tddy-session-lifecycle -p tddy-daemon-rpc --all-targets -- -D warnings`) is clean apart from master's existing unused `tddy_fs::Fs` import at `tddy-session-activity/src/session_deletion.rs:10`, which this change does not touch. The run passed with `-A unused_imports`, and no unused import is reported in the touched crates.

## TODO

- [x] Record initial discovery (`2026-12-09-hard-stop-terminate-task-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved by the operator, 2026-12-09)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code (2026-12-10; `cargo check --all-targets` green on all touched crates; unit suites green: session_stop 3/3, stop_target 5/5, terminate_task 2/2, main_exit 5/5)
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass (BLOCKED 2026-12-10: host disk exhausted, 3.3Gi free, other worktrees' builds untouchable; integration suites + clippy + cypress spec not yet run)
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
