# Changeset: an agent that outlives its stop grace is captured before it is killed

**Date**: 2026-12-09
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — two crates (a new leaf crate `tddy-process-capture`, plus `tddy-agent-launch`), spawned-process seams (`sample`, `footprint`, `vmmap`, `ps`) with per-tool timeouts, platform-split code (macOS / Linux), ordering inside n1's task (capture, then kill, with cancel cutting the capture short), a proto field
**Base**: `feature/hard-stop/terminate-task` (n1)

## Initial Discovery

[2026-12-09-hard-stop-freeze-capture-initial-discovery.md](./2026-12-09-hard-stop-freeze-capture-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| [2026-12-06-macos-only-session-process-tests-not-yet-executed.md](../todo/2026-12-06-macos-only-session-process-tests-not-yet-executed.md) | ⚠ **During.** This node's macOS capture tests (`sample`, `footprint`, `vmmap`) are `#[cfg(target_os = "macos")]`, and CI runs Linux. The changeset records each macOS test's local run in Validation Results, so this node does not add to that record's debt silently. |
| The #1167 post-mortem review (open PR, not on `master`) | ℹ **Answered.** Its M1 "forensics before the kill" is this node. Its file is not on `master`, so nothing is claimed or deleted here. |

## Affected Packages

- **`tddy-process-capture`** (new leaf crate, workspace member, no new external dependency). Captures one process deep and its tree shallow, and writes the capture directory.
- [`tddy-agent-launch`](../../../packages/tddy-agent-launch/README.md): the capture step in n1's `TerminateAgent`, and the notification.
- [`tddy-daemon-kernel`](../../../packages/tddy-daemon-kernel/README.md): `session_stop.capture_budget_secs`, `SessionNotificationSource::AgentCaptured` and its notice.
- [`tddy-service`](../../../packages/tddy-service/README.md): `SignalSessionResponse.capture_path = 5`.

## Related Feature Documentation

- [PRD-2026-12-09-hard-stop-freeze-capture.md](../../ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md)

## Summary

Nobody captured the 2026-12-06 frozen agents before they were killed, so what their main thread was doing is still unknown. After this change, when a termination task's grace runs out and the agent is still alive, the task **captures** it before the SIGKILL:

- **The agent root, in depth:**
  - macOS: `sample <pid> 3`, `footprint <pid>` and `vmmap --summary <pid>`.
  - Linux: `/proc/<pid>/{status,stat,wchan,stack}` and every thread's `/proc/<pid>/task/<tid>/{stat,wchan,stack}` where readable.
- **The whole tree, shallowly:** `ps -o pid,ppid,stat,wchan,rss,etime,command` for every process in it.

Each tool runs under its own timeout. The whole capture is bounded by `session_stop.capture_budget_secs` (default 10).

The capture is written to `<session dir>/artifacts/freeze-captures/<UTC time>-<trigger>/`, one file per tool plus `summary.json`. The termination task's log names the directory, the daemon logs it at warn, and an **AttentionRequired** session notification carries its path. A tool that fails or times out is recorded in `summary.json` with its error, and never delays the kill past the budget.

## Responsibility

- **`tddy-process-capture`**:
  - types: `CaptureRequest { root_pid, root_start, trigger, out_dir_parent, budget }`, `CaptureTrigger::StopGraceExpired` (the enum n4 extends), `CaptureReport { dir, tools: Vec<ToolOutcome>, tree_pids }` and `ToolOutcome { name, file, status: Ok | Failed(String) | TimedOut, duration }`;
  - `capture_process(request) -> io::Result<CaptureReport>`;
  - the per-platform tool list;
  - `summary.json`.
- **The capture step in `TerminateAgent`** (n1's body):
  - When the grace expires and the root is still the same process, the task captures, then kills.
  - A cancel during the capture abandons it and kills at once, logging "capture abandoned".
  - The task log lines name the directory and each tool's outcome.
- **`TerminationOutcome::KilledAfterGrace` gains `capture: Option<PathBuf>`**, and `SignalSessionResponse.capture_path = 5`.
- **`DaemonConfig.session_stop.capture_budget_secs`**, default 10.
- **`SessionNotificationSource::AgentCaptured` and `CaptureNotice { trigger, path, pid }`**: published AttentionRequired. Today's subscribers decide whether they want it, so the web relay passes it through and Telegram forwards it as its attention rule does.
- **A future-enhancement todo** for viewing captures in the web UI (operator, 2026-12-09).

## Boundaries

This node does **not**:
- change when a stop escalates, its grace, or which stops use the task (n1);
- detect a freeze in a running session (n4 calls this node's `capture_process` with its own trigger);
- show captures in the web UI (a todo);
- capture supervisor-brokered children (n1's todo);
- add an external dependency: the tools are the OS's own, and `/proc` is read directly.

## Placement

**Streak:** `#hard-stop`, n2 of 5.
**Unit:** stack `terminate-task`, position 2 of 5 (n1 · **n2** · n3 · n4 · n5).
**Base:** `feature/hard-stop/terminate-task` (n1).
**Why stacked:** the capture step lives inside n1's `TerminateAgent`, and its acceptance tests run n1's termination task end to end.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 terminate-task | `TerminateAgent` (SIGTERM, grace, SIGKILL), `StopTarget` with pid + start, `TerminationOutcome`, `session_stop.grace_secs`, `SignalSessionResponse.task_id`/`.outcome` | inserts the capture between "grace expired" and "SIGKILL"; adds `capture` to `KilledAfterGrace`; adds `capture_budget_secs` beside `grace_secs` | change the grace, the routing of any stop, cancel semantics or the group rule |

## Draft PR contract

The first push publishes:

- the new crate `tddy-process-capture`, with its types and `capture_process`, bodies `// TODO(freeze-capture): implement`;
- `capture_budget_secs`, `AgentCaptured`, `CaptureNotice` and the proto field;
- the failing tests below.

## Green wave

**Wave:** 2 of 3.
**Greenable independently:** not before n1 is green. The acceptance tests drive n1's task to its grace expiry, which is behaviour n1 implements. The crate's own unit tests need nothing from n1.
**Concurrent with:** n3.
**Blocks:** n4, whose watchdog captures through `capture_process`.

    n1 ⇒ n2 ⇒ n4      n1 ⇒ n3 ⇒ n5

## Scope

- [ ] `tddy-process-capture`: root deep, tree shallow, per platform, per-tool timeouts, a total budget, and `summary.json`.
- [ ] The termination task captures before the SIGKILL. A cancel abandons the capture.
- [ ] The capture directory is named in the task log, the daemon log, the stop's answer (`capture_path`) and an AttentionRequired notification.
- [ ] `session_stop.capture_budget_secs`, default 10.
- [ ] A future-enhancement todo for viewing captures in the web UI.

## Technical Changes

### State A

Nothing captures a process anywhere in the repo (discovery § 5). `tddy-metrics/src/process_tree.rs` walks a tree (pid, ppid, comm, RSS, footprint, CPU) but reads no thread state or stack.

### State B

A frozen agent's last seconds are on disk next to its session, and the operator is told where.

### Delta

Per the Responsibility section.

## Implementation Milestones

- [ ] Linux capture writes `status`, `stat`, `wchan`, `stack` (or the error that kept it from being read), the thread files and `ps.txt`.
- [ ] macOS capture writes `sample.txt`, `footprint.txt`, `vmmap.txt` and `ps.txt`.
- [ ] A tool that hangs is cut at its timeout. The capture finishes within its budget.
- [ ] `TerminateAgent` captures, then kills. A cancel mid-capture kills at once.
- [ ] Notification and `capture_path`.

## Testing Plan

- **Crate unit/integration tests** (`packages/tddy-process-capture/tests/`):
  - Linux: real `/proc` reads of a stub process.
  - macOS: real `sample`/`footprint`/`vmmap`.
  - A fake tool on `PATH` that never exits proves the timeout and the budget.
- **Termination acceptance** (`tddy-daemon-rpc/tests/terminate_session_acceptance.rs`, extending n1's file): an agent that ignores SIGTERM (grace 1 s) leaves a capture directory whose `summary.json` names the root pid.
- No hard-coded sleeps: the stub signals readiness on stdout, and the hanging tool is held on a stdin pipe.

## Acceptance Tests

| Test | File |
|---|---|
| `an_agent_still_alive_after_its_grace_is_captured_before_it_is_killed` | `packages/tddy-daemon-rpc/tests/terminate_session_acceptance.rs` |
| `the_stop_answers_the_capture_directory_and_the_task_log_names_it` | same |
| `cancelling_a_termination_task_during_its_capture_kills_the_agent_at_once` | same |
| `an_agent_that_exits_on_sigterm_is_never_captured` | same |
| `a_captured_agent_raises_an_attention_notification_naming_the_capture` | `packages/tddy-session-lifecycle/tests/agent_capture_notification.rs` |

Unit/integration tests:

| Test | File |
|---|---|
| a linux capture records the root's status, stat, wchan and stack, and each thread's | `packages/tddy-process-capture/tests/linux_capture.rs` |
| a macos capture records sample, footprint and vmmap of the root | `packages/tddy-process-capture/tests/macos_capture.rs` |
| every process of the tree has a ps line | `packages/tddy-process-capture/tests/tree_capture.rs` |
| a tool that never exits is cut at its timeout and the capture still finishes within budget | `packages/tddy-process-capture/tests/capture_budget.rs` |
| a tool that fails is recorded in the summary with its error | same |
| `capture_budget_secs` defaults to 10 | `packages/tddy-daemon-kernel/src/config/session_stop.rs` |

## Technical Debt & Production Readiness

## Decisions & Trade-offs

These are the operator's decisions, made on 2026-12-09:

- **The capture is root deep, tree shallow, and bounded.**
- **The capture goes to the session directory**, with a log line and a notification. Viewing it on the web is a todo.

Planner choices, approved by the operator with the pass-1 drafts on 2026-12-09:

- **A new leaf crate rather than a module in `tddy-metrics`.** `tddy-metrics` is the Prometheus registry and listener, and a capture runs tools and writes files. The new crate depends on `tddy-metrics` only for `ProcessTree::walk`.
- **The budget is separate from the grace.** A capture's worst case adds `capture_budget_secs` to the stop. n3 and n5 size their bounds from `grace + budget`.
- **A capture tool that cannot read the process is not an error of the stop.** For example, `sample` lacks `task_for_pid` rights when the agent runs as another OS user. The tool's error is recorded and the kill goes ahead.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

## TODO

- [x] Record initial discovery (`2026-12-09-hard-stop-freeze-capture-initial-discovery.md`)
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
