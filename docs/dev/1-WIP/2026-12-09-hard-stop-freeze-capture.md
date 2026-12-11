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
  - types:
    - `CaptureRequest { root_pid, trigger, out_dir_parent, budget, tool_timeout }`;
    - `CaptureTrigger::StopGraceExpired`, the enum n4 extends;
    - `CaptureReport { dir, root_pid, trigger, tree_pids, tools, duration_ms }`, which is also the `summary.json` content;
    - `ToolOutcome { name, file, status, duration_ms }`, with `ToolStatus::{Ok, Failed(String), TimedOut, SkippedOverBudget}`;
    - `CaptureTool { name, file, kind: ToolKind::{Command, ProcFiles} }`.
  - `async capture_process(request) -> io::Result<CaptureReport>`: the platform's tools.
  - `async capture_with(request, tree_pids, tools)`: the bounded runner, which tests drive with tools they choose.
  - `read_summary(dir)`.
  - The per-platform tool list: `CaptureTool::for_root`, `CaptureTool::for_tree`.
  - The root's identity (its start time) is checked by the caller, n1's `StopTarget::is_running`, right before it asks for a capture. The crate does not depend on `tddy-cli-sessions`.
- **`tddy-agent-launch::terminate_capture`**:
  - `AgentCapturer`, a port, with `OsCapturer` as the daemon's implementation;
  - `CaptureStep { capturer, into, budget, announce }`;
  - `CaptureAnnouncer { bus, session_id, os_user, label }`;
  - `notification_for_capture`;
  - `FREEZE_CAPTURES_DIR` and `freeze_captures_dir`.
  - `TerminateAgent` gains `capture: Option<CaptureStep>`. It is `None` for a SIGKILL the caller asked for.
- **The capture step in `TerminateAgent`** (n1's body):
  - When the grace expires and the root is still the same process, the task captures, then kills.
  - A cancel during the capture abandons it and kills at once, logging "capture abandoned".
  - The task log lines name the directory and each tool's outcome.
- **`TerminationOutcome::KilledAfterGrace` gains `capture: Option<PathBuf>`**, and `SignalSessionResponse.capture_path = 5`.
- **`DaemonConfig.session_stop.capture_budget_secs`**, default 10.
- **`SessionNotificationSource::AgentCaptured` and `CaptureNotice { trigger, path, pid }`**, carried in a new field `SessionNotification.captured: Option<CaptureNotice>` (server-side only). It is published AttentionRequired.
  - Today's subscribers decide whether they want it. The source is mapped in each one:
    - Telegram forwards it;
    - no session-watch kind matches it;
    - the project log stores it as `agent_captured`;
    - the web relay sends it as `SESSION_NOTIFICATION_SOURCE_AGENT_CAPTURED = 7`.
  - Every existing `SessionNotification` literal gains `captured: None`: 55 literals in 45 files.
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

## Green steps

For the implementer, in order. Work on top of a green n1 (#1189): rebase onto it first.

1. **`SessionStopConfig::capture_budget`**: `Duration::from_secs(self.capture_budget_secs)`.
2. **`tddy-process-capture`**:
   - `CaptureTool::for_root`:
     - macOS: `sample <pid> 3 -file`, or its stdout; `footprint <pid>`; `vmmap --summary <pid>`, into `sample.txt`, `footprint.txt` and `vmmap.txt`;
     - Linux: one `ProcFiles { pid }` into `proc.txt`;
     - none elsewhere.
   - `for_tree`: `ps -o pid,ppid,stat,wchan,rss,etime,command -p <pids,…>` into `ps.txt`.
   - `capture_with`:
     - create `<parent>/<%Y%m%dT%H%M%SZ>-<label>` with chrono UTC;
     - run each tool in order under `min(tool_timeout, budget left)`, with `kill_on_drop` children, where stdout is the file and stderr feeds `Failed`;
     - for `ProcFiles`, write one `== /proc/<pid>/<file> ==` section per file, holding the content or the read error, then the same for each `task/<tid>` entry;
     - once the budget is spent, mark the remaining tools `SkippedOverBudget`;
     - write `summary.json` with `serde_json::to_vec_pretty`.
   - `capture_process`: `tddy_metrics::process_tree::ProcessTree::walk(&[root])`, with the root first. If the walk fails, record `[root]` alone. Then the two tool lists.
   - `read_summary`.
   - Turns green the crate's tests (run `macos_capture` locally and record the run in Validation Results).
3. **`terminate_capture`**:
   - `OsCapturer` calls `capture_process`;
   - `freeze_captures_dir` is `session_dir.join(FREEZE_CAPTURES_DIR)`;
   - `notification_for_capture` builds: AttentionRequired, source `AgentCaptured`, text `📸 Session {label}: agent {pid} outlived its stop grace; captured to {path}`, and `captured: Some(notice)`.
4. **The capture step in `TerminateAgent::run`**. When the grace runs out and `target.is_running`, with `capture` set:
   - log "grace ran out; capturing <pid> (budget <n>s)";
   - `tokio::select!` over `cancel_token().cancelled()` (log "capture abandoned", SIGKILL now, `KilledOnCancel`) and `timeout(budget, capturer.capture(..))`;
   - on `Ok(report)`, log the directory and one line per tool (`name: status`), warn-log it, publish `notification_for_capture` through `announce`, and carry `Some(dir)` in `KilledAfterGrace.capture`;
   - on a timeout or `Err`, log it and use `capture: None`;
   - then SIGKILL as n1 does.
   - Turns green `termination_capture.rs`.
5. **The daemon's stop path** (n1's `terminate_session_dir`):
   - build the `CaptureStep` from `config.session_stop.capture_budget()`, `freeze_captures_dir(session_dir)` and `Arc::new(OsCapturer)`;
   - build `announce` from the host's `session_notification_bus`, when one is installed, plus the session's owner and its `resolve_session_label` label;
   - answer `capture_path` (and the `TerminateSession` tool's `capture_path`);
   - pass `capture: None` for a caller-requested SIGKILL.
   - Turns green the three `terminate_session_acceptance.rs` capture tests and `agent_capture_notification.rs`.
6. **The forwarded-stop deadline** (n1's `stop_answer_deadline`) now also covers the capture: make it `grace + capture_budget + STOP_ANSWER_SLACK`, and update n1's unit test to match.
7. **Gates**:
   - `./dev cargo clippy -p tddy-process-capture -p tddy-daemon-kernel -p tddy-agent-launch -p tddy-session-activity -p tddy-telegram-control -p tddy-session-lifecycle -p tddy-daemon-rpc --all-targets -- -D warnings`;
   - `cargo fmt`;
   - scoped `./test`.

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
| `an_agent_that_exits_on_sigterm_is_never_captured` | same |
| `cancelling_a_termination_task_during_its_capture_kills_the_agent_at_once` | `packages/tddy-agent-launch/tests/termination_capture.rs` |
| `a_capture_that_outlasts_its_budget_is_abandoned_and_the_agent_killed_anyway` | same |
| `a_captured_agent_raises_an_attention_notification_naming_the_capture` | `packages/tddy-session-lifecycle/tests/agent_capture_notification.rs` |

The two `termination_capture.rs` tests run n1's task directly over a real stub agent, with an `AgentCapturer` the test controls: a capture that never ends. A real capture on Linux reads `/proc` in milliseconds, so through the daemon a cancel could not reliably land mid-capture.

Unit/integration tests:

| Test | File |
|---|---|
| a linux capture records the root's status, stat, wchan and stack, and each thread's | `packages/tddy-process-capture/tests/linux_capture.rs` |
| a macos capture records sample, footprint and vmmap of the root | `packages/tddy-process-capture/tests/macos_capture.rs` |
| every process of the tree has a ps line | `packages/tddy-process-capture/tests/tree_capture.rs` |
| a capture is written to a directory named for its time and trigger | same |
| a tool that never exits is cut at its timeout and the capture still finishes within budget | `packages/tddy-process-capture/tests/capture_budget.rs` |
| a tool that fails is recorded in the summary with its error | same |
| `capture_budget_secs` defaults to 10 | `packages/tddy-daemon-kernel/src/config/session_stop.rs` |
| a capture raises an attention notification naming its directory | `packages/tddy-agent-launch/src/terminate_capture.rs` |
| a session's captures live under its artifacts | same |

## Technical Debt & Production Readiness

## Decisions & Trade-offs

These are the operator's decisions, made on 2026-12-09:

- **The capture is root deep, tree shallow, and bounded.**
- **The capture goes to the session directory**, with a log line and a notification. Viewing it on the web is a todo: `docs/dev/todo/2026-12-09-freeze-captures-are-not-viewable-on-the-web.md`.
- **The notification carries a structured `CaptureNotice`** in a new `SessionNotification.captured` field. This is the operator's choice in pass 2, on 2026-12-09, over putting the path in `text` only. It costs `captured: None` in every existing literal.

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

**Red state, 2026-12-09.** These runs are scoped and on macOS. Every new test fails on `todo!()`, or on the answer or capture that is not there yet. Every existing test in the touched targets passes: the whole `tddy-session-activity` and `tddy-telegram-control` suites, which the 55 `captured: None` literals reach, and the 4 existing `terminate_session_acceptance` tests. n1's 5 tests in that file are still red, as they were on #1189.

| Target | New, failing |
|---|---|
| `tddy-process-capture` (`capture_budget`, `tree_capture`, `macos_capture`) | 5. `linux_capture` compiles out on macOS; CI's Linux run reaches it |
| `tddy-daemon-kernel --lib config::session_stop` | 1 (`capture_budget`) |
| `tddy-agent-launch --lib terminate_capture` | 2 |
| `tddy-agent-launch --test termination_capture` | 2 |
| `tddy-daemon-rpc --test terminate_session_acceptance` | 3 capture tests |
| `tddy-session-lifecycle --test agent_capture_notification` | 1 |

Scoped clippy (`--all-targets -- -D warnings`) over the 8 touched crates is clean. As on #1189, the only warning is master's unused import in `tddy-session-activity/src/session_deletion.rs:10`, which the run allowed. `cargo fmt --check` is clean. `tddy-desktop`'s tests compile (`cargo check --tests -p tddy-desktop`).

**Green state, 2026-12-11.** Rebased onto n1-final (`94ad92d4c`): n1's rewrite of `terminate_task.rs` and the `#key-unlock` `passphrase` field (which collides with `captured: None` in 51 files, and with `AGENT_CAPTURED = 7` in `activity.proto`) are resolved by keeping both; the generated `*_pb.ts` files are regenerated, so the relay's value is `AGENT_CAPTURED = 8`. The red stand-in tree needed one fix: a backgrounded `cat` loses the test's stdin pipe, so it reads `<&0` explicitly. Every new test passes; every existing test in the touched targets passes.

| Target | Result |
|---|---|
| `tddy-process-capture` (lib, `capture_budget`, `tree_capture`, `macos_capture`) | all pass, incl. the macOS `sample`/`footprint`/`vmmap` run on this machine |
| `tddy-daemon-kernel` | all pass, incl. `capture_budget` and the updated `stop_answer_deadline` test |
| `tddy-agent-launch` (lib + all integration targets) | all pass, incl. 2 `termination_capture` |
| `tddy-daemon-rpc --test terminate_session_acceptance` | 12/12, incl. 3 capture tests |
| `tddy-session-lifecycle --test agent_capture_notification` | 1/1 |
| `tddy-session-lifecycle` (whole package) | pass except 11 environment-bound binaries (SSH targets, sandboxes, LiveKit, nix paths — e.g. `close_target_session` fails in its setup helper on the missing `buildbox` key); every close/delete/escalation/notification suite passes (`close_session` 66/66, `delete_session_escalation` 2/2) |
| `tddy-telegram-control`, `tddy-tool-engine` | all pass (607 tests, 0 failed) |
| `tddy-session-activity` | 526 passed, 0 failed |

Scoped clippy (`--all-targets -- -D warnings`, plus `tddy-tool-engine`) is clean except the known master warning above, allowed as before. `cargo fmt --check` is clean. `scripts/generated-code.sh check` is clean. `cargo check --tests -p tddy-desktop` compiles.

## TODO

- [x] Record initial discovery (`2026-12-09-hard-stop-freeze-capture-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved by the operator, 2026-12-09)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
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
