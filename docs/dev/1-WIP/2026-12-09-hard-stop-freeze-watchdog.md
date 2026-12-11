# Changeset: a running session that has gone quiet for 50 minutes is captured and the operator told

**Date**: 2026-12-09
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — several crates (`tddy-session-activity`, `tddy-session-lifecycle`, `tddy-daemon-kernel`, `tddy-daemon`), a periodic runtime task, a time-driven state machine (once-per-episode, re-arm), three signal sources (hook reports, PTY output, process CPU)
**Base**: `feature/hard-stop/shutdown-tasks` (n3) — flattened; the real dependency is n2

## Initial Discovery

[2026-12-09-hard-stop-freeze-watchdog-initial-discovery.md](./2026-12-09-hard-stop-freeze-watchdog-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| `packages/tddy-session-activity/docs/code-issues/complexity-service-stream-acp-replay.md` | — **Unrelated.** The watchdog is a new module and edits no ACP replay code. |
| The #1167 post-mortem review (open PR) | ℹ **Answered.** Its R5 asks for a stall watchdog and warns against a same-call-id repeat count, which Cursor's `AwaitShell` would trip constantly. This node implements R5 without a repeat count. |

## Affected Packages

- [`tddy-session-activity`](../../../packages/tddy-session-activity/README.md): `freeze_watchdog.rs`, the pure state machine.
- [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/README.md): the observation gathering and the capture task.
- [`tddy-daemon-kernel`](../../../packages/tddy-daemon-kernel/README.md): `DaemonConfig.freeze_watchdog`, and `CaptureTrigger`'s notice variant.
- [`tddy-daemon`](../../../packages/tddy-daemon/README.md): the runtime task that ticks the watchdog.
- `tddy-process-capture` (n2): the `CaptureTrigger::QuietTooLong` variant.

## Related Feature Documentation

- [PRD-2026-12-09-hard-stop-freeze-watchdog.md](../../ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-watchdog.md)

## Summary

On 2026-12-06 the agents' event loops stopped about 14 minutes before anyone tried to stop them. A capture taken then is the best evidence, and a stop-time capture comes too late to get it.

After this change, a watchdog checks every live local session once a minute. It flags a session whose agent is **mid-turn** (status `Running` or `ExecutingTool`, so not waiting for the operator or a prompt) and which has been **all quiet** for `freeze_watchdog.quiet_minutes` (default **50**). All quiet means:

- no hook status report;
- no new PTY output;
- no CPU time gained by the agent's process tree.

A flagged session is captured once, through n2's capture with trigger `quiet-too-long`, in a kept task of kind `capture_agent`. The operator is sent an attention notification naming the capture. The watchdog **never kills**. The operator decides, and Terminate escalates. Any activity re-arms it.

## Responsibility

- `tddy-session-activity::freeze_watchdog`:
  - `FreezeWatchdog::new(quiet: Duration)`;
  - `observe(session_id, Observation { phase, last_report_at, pty_end_offset, tree_cpu_seconds, at }) -> Option<FreezeVerdict>`, which fires once per quiet episode and re-arms on any change of report time, offset or CPU, or on a phase change;
  - `forget(session_id)`.
- `DaemonConfig.freeze_watchdog: FreezeWatchdogConfig { enabled: bool = true, quiet_minutes: u64 = 50 }`.
- The gathering (`tddy-session-lifecycle`):
  - per live local session: phase and `updated_at` from `.session.yaml`;
  - the main terminal's capture `end_offset` from `CliSessionManager`;
  - the tree's CPU from `ProcessTree::walk` over `session_process_roots`.
- On a verdict: spawn a `capture_agent` kept task that runs `capture_process` with `CaptureTrigger::QuietTooLong`, and publish n2's `AgentCaptured` notice.
- The runtime task in `tddy-daemon` that ticks every 60 s while `enabled`.
- Surface, as published:
  - `tddy-session-activity::freeze_watchdog::{FreezeWatchdog, Observation { phase: ActivityPhase, last_report_at: Option<String>, pty_end_offset, tree_cpu_seconds, at: Instant }, FreezeVerdict { session_id, quiet_for }}`;
  - `tddy-daemon-kernel::config::{FreezeWatchdogConfig, DEFAULT_QUIET_MINUTES, FREEZE_WATCHDOG_TICK}`;
  - `tddy_process_capture::CaptureTrigger::QuietTooLong` (`quiet-too-long`);
  - `tddy-session-lifecycle::connection_service::svc_freeze_watchdog`:
    - `CAPTURE_TASK_KIND`;
    - `DaemonSessionHost::{freeze_observations, tick_freeze_watchdog(&mut FreezeWatchdog, Instant), spawn_quiet_capture}`;
    - `spawn_freeze_watchdog(host, &config) -> Option<JoinHandle>`.
  - `StandInTemperament::SitsSilent` (test util): a stub that blocks reading its terminal, so it writes nothing, uses no CPU, and is ended by any signal.

## Boundaries

This node does **not**:
- kill, signal or terminate anything (operator, 2026-12-09: detect, capture, notify);
- watch remote-target sessions (they have no local process tree; metrics already skip them);
- change the capture itself (n2) or the termination task (n1);
- count repeated tool calls (an `AwaitShell` poll would trip it constantly).

## Placement

**Streak:** `#hard-stop`, n4 of 5.
**Unit:** stack `terminate-task`, position 4 of 5 (n1 · n2 · n3 · **n4** · n5).
**Base:** `feature/hard-stop/shutdown-tasks` (n3).
**Why stacked:** it consumes n2's `capture_process`, `CaptureTrigger` and `AgentCaptured`. It sits above n3 only because the stack is linear.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n2 freeze-capture | `tddy_process_capture::{capture_process, CaptureRequest, CaptureTrigger}`, `SessionNotificationSource::AgentCaptured`, `CaptureNotice` | captures a flagged session with a new trigger variant and publishes the same notice | change the capture's tools, budget, directory layout or summary |
| n1 terminate-task | (transitively) nothing called. The `capture_agent` task follows the `terminate_session` task's kept, logged shape | — | spawn termination tasks |

## Draft PR contract

The first push publishes `FreezeWatchdog`, `Observation`, `FreezeVerdict`, `FreezeWatchdogConfig`, `CaptureTrigger::QuietTooLong` and `CAPTURE_TASK_KIND`, with `// TODO(freeze-watchdog): implement` bodies. It also carries the failing tests below.

## Green wave

**Wave:** 3 of 3.
**Greenable independently:** not before n2 is green. The acceptance test asserts the capture directory a flagged session leaves, which is n2's behaviour. The state machine's unit tests need nothing.
**Concurrent with:** n5.
**Blocks:** nothing.

    n1 ⇒ n2 ⇒ n4      n1 ⇒ n3 ⇒ n5

## Scope

- [ ] The state machine: all quiet for `quiet` while active is flagged once, re-arms on activity, never flags an idle or waiting session.
- [ ] Config `freeze_watchdog.{enabled, quiet_minutes}` with defaults true and 50.
- [ ] Gathering from `.session.yaml`, the PTY capture offset and the process tree.
- [ ] A `capture_agent` kept task plus an attention notification.
- [ ] The runtime tick.

## Technical Changes

### State A

The daemon has the signals but no watchdog:

- `.session.yaml` `activity_status` plus `updated_at` (`tddy-changeset/src/session_metadata.rs:395-414`);
- the phase rule (`idle_transitions.rs`);
- the PTY `end_offset` (`tddy-task/src/terminal_capture.rs:106`);
- the per-session CPU walk (`tddy-metrics-store/src/session_processes.rs`, #1168).

### State B

A session stuck mid-turn is captured while it is still stuck, and the operator is told within about a minute of `quiet_minutes`.

### Delta

Per the Responsibility section.

## Implementation Milestones

- [ ] State machine unit tests pass with explicit instants (no clock, no sleeps).
- [ ] Gathering returns an `Observation` per live local session.
- [ ] Verdict → `capture_agent` task + notification.
- [ ] Runtime tick wired, off when `enabled: false`.

## Green steps

For the implementer, in order, on a green n2 (#1192).

1. **`FreezeWatchdogConfig::quiet`**: `Duration::from_secs(quiet_minutes * 60)`.
2. **`FreezeWatchdog::observe`**:
   - The first observation of a session is stored with `quiet_since = at`, and it is not flagged.
   - Any later change of `phase`, `last_report_at` or `pty_end_offset`, or a `tree_cpu_seconds` change past 0.05 s, resets `quiet_since = at` and `flagged = false`. The epsilon is load-bearing: the OS accounts whole wakeups, so a `cat`-blocked agent accrues ~1 ms of CPU noise between ticks and exact `f64` equality flakes the acceptance run; 0.05 s sits 100x above that noise and 10x below the 0.5 s growth the unit tests pin as activity.
   - When `phase == Active`, not `flagged`, and `at - quiet_since >= quiet`: set `flagged`, and answer the verdict with `quiet_for = at - quiet_since`.
   - Store the observation as `last`.
   - `forget` removes the session.
   - Turns green the seven unit tests.
3. **`freeze_observations`**:
   - Take every session in `cli_manager.live_agent_sessions()` that is not a remote-target session (skip them as `session_process_roots` does).
   - `phase_of(activity_status)` and `updated_at` come from `.session.yaml`.
   - `pty_end_offset` is the main handle's `capture.lock().end_offset()`.
   - `tree_cpu_seconds` is `ProcessTree::walk(&roots).cpu_seconds()`, over the roots `session_process_roots` already computes for metrics (#1168); reuse it, and do not re-derive it.
4. **`spawn_quiet_capture`**:
   - A `TaskSpec { kind: CAPTURE_TASK_KIND, session_id, retention: Kept, with_log: true }` task.
   - Its body runs `capture_process(CaptureRequest { root_pid, trigger: QuietTooLong, out_dir_parent: freeze_captures_dir(session_dir), budget: session_stop.capture_budget(), tool_timeout: DEFAULT_TOOL_TIMEOUT })` (n2's), and logs the directory and each tool.
   - It publishes `notification_for_capture` (n2's) on the host's notification bus with `trigger: "quiet-too-long"`.
   - It sends no signal, ever.
5. **`tick_freeze_watchdog`**:
   - Observe every session.
   - `forget` each previously watched session that is no longer in the observations.
   - `spawn_quiet_capture` for each verdict, and answer the tasks.
   - Turns green `freeze_watchdog.rs`.
6. **`spawn_freeze_watchdog`**:
   - `None` when `!config.enabled`.
   - Otherwise spawn a loop on a `tokio::time::interval(FREEZE_WATCHDOG_TICK)` holding a `FreezeWatchdog::new(config.quiet())`, ticking at `Instant::now()`.
   - Wire it in `tddy-daemon/src/runtime/tasks.rs` beside the other runtime tasks, and abort it at shutdown before `shut_down_children`.
7. **Gates**:
   - `./dev cargo clippy -p tddy-process-capture -p tddy-daemon-kernel -p tddy-session-activity -p tddy-session-lifecycle -p tddy-daemon --all-targets -- -D warnings`;
   - `cargo fmt`;
   - scoped `./test`.

## Testing Plan

- **Unit** (`freeze_watchdog.rs`): pure, with `Instant`s built by the test.
- **Integration** (`tddy-session-lifecycle/tests/freeze_watchdog.rs`): an in-process host, a stub agent held on a stdin pipe (no output, no CPU), a reported `ExecutingTool` status, and the watchdog built with `quiet = 1 s` and ticked by the test. It asserts a `capture_agent` task, a capture directory and a notification. A second tick asserts no second capture. A new status report re-arms it.

## Acceptance Tests

| Test | File |
|---|---|
| `a_session_quiet_mid_turn_for_the_configured_time_is_captured_and_the_operator_told` | `packages/tddy-session-lifecycle/tests/freeze_watchdog.rs` |
| `a_frozen_session_is_captured_once_per_quiet_episode` | same |
| `a_session_waiting_for_the_operator_is_never_flagged` | same |
| `the_watchdog_never_signals_the_agent` | same |

The re-arm on activity is pinned at the unit level (`after_a_verdict_activity_re_arms_the_watchdog`), not through the daemon.

Unit tests:

| Test | File |
|---|---|
| quiet for less than the threshold is not flagged | `packages/tddy-session-activity/src/freeze_watchdog.rs` |
| a hook report, PTY output or CPU growth restarts the quiet period | same |
| an idle or gone session is never flagged | same |
| after a verdict, activity re-arms the watchdog | same |
| quiet for the threshold is flagged once | same |
| a session that turns active starts its quiet period then | same |
| a forgotten session starts over | same |
| `freeze_watchdog` defaults to enabled and 50 minutes | `packages/tddy-daemon-kernel/src/config/freeze_watchdog.rs` |
| the watchdog can be turned off | same |

## Technical Debt & Production Readiness

## Decisions & Trade-offs

These are the operator's decisions, made on 2026-12-09:

- **Detect, capture and notify. Never kill.**
- **All quiet for a configured time, default 50 minutes, only while active**, never while waiting on a prompt.

Planner choices, approved by the operator with the pass-1 drafts on 2026-12-09:

- **The watchdog's capture runs as a kept `capture_agent` task**, so its log is in Tasks next to the termination task's.
- **All three signals must be quiet.** CPU growth alone re-arms it. A thinking model's agent waits on the network at near-zero CPU, but its PTY or hooks move within 50 minutes.
- **The tick is 60 s**, so a verdict arrives at most a minute after the threshold.

Pass-2 planner choices. The operator asked for n4 and n5 to be finished without stopping (2026-12-09), so these were not put to them:

- **The tick takes the instant as an argument, and the watchdog is a `&mut` the runtime loop owns.** That keeps every test free of clocks and sleeps.
- **The watchdog's capture publishes n2's `AgentCaptured` notice**, with trigger `quiet-too-long`, rather than a source of its own. A surface tells the two triggers apart by `CaptureNotice.trigger`.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

**Red state, 2026-12-09.** These runs are scoped and on macOS. Every new test fails on `todo!()`, and the existing tests in the touched targets pass, including `delete_session` (8), which uses the extended `held_agents.rs`.

| Target | New, failing |
|---|---|
| `tddy-session-activity --lib freeze_watchdog` | 7 |
| `tddy-daemon-kernel --lib config::freeze_watchdog` | 1 (`quiet()`). `the_watchdog_can_be_turned_off` passes: the field is surface |
| `tddy-session-lifecycle --test freeze_watchdog` | 4 |

Scoped clippy (`-p tddy-process-capture -p tddy-daemon-kernel -p tddy-session-activity -p tddy-session-lifecycle --all-targets -- -D warnings`) is clean, except for master's existing unused import in `session_deletion.rs:10`, which the run allowed. `cargo fmt --check` is clean.

**6e review.** The operator asked on 2026-12-09 for n4 and n5 to be finished without stopping. These tests were therefore accepted by the planner, not reviewed by the operator, and the final report lists them.

## TODO

- [x] Record initial discovery (`2026-12-09-hard-stop-freeze-watchdog-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (pre-approved: the operator asked for n4–n5 to be finished without stopping, 2026-12-09)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code (2026-12-11: observe/forget, quiet(), gathering, capture task, tick, runtime wiring; scoped gates green, see Validation Results)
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
