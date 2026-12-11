# Changeset: shutdown ends every agent through termination tasks and waits for them

**Date**: 2026-12-09
**Status**: 🚧 In Progress
**Type**: Bug fix
**Complexity**: 4 — several crates (`tddy-session-lifecycle`, `tddy-cli-sessions`, `tddy-agent-launch`, `tddy-desktop`), shutdown ordering and concurrency, install-script units and a production config value
**Base**: `feature/hard-stop/freeze-capture` (n2) — flattened; the real dependency is n1

## Initial Discovery

[2026-12-09-hard-stop-shutdown-tasks-initial-discovery.md](./2026-12-09-hard-stop-shutdown-tasks-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| [2026-09-15-the-daemon-orphans-its-sandbox-children-on-shutdown.md](../todo/2026-09-15-the-daemon-orphans-its-sandbox-children-on-shutdown.md) | ⚠ **During.** `shut_down_children` stays the one named seam. This node adds a first phase (terminate the held mains through tasks, then wait) before the existing `kill_all` → jails → workspace jails, and must not drop any of them. The record's open half (restart policy, crash detector) is unrelated. |
| [2026-08-03-tddy-supervisor-deliberate-gaps-and-follow-ups.md](../todo/2026-08-03-tddy-supervisor-deliberate-gaps-and-follow-ups.md) | ⚠ **During.** In system mode the daemon is the supervisor's child. The supervisor SIGTERMs it, waits `shutdown_grace_secs` (20 in `supervisor.yaml.production`), then SIGKILLs the group. A daemon that now waits `grace + capture budget` (40 s by default) needs that grace raised. This node raises the production value and the unit's `TimeoutStopSec`. |

## Affected Packages

- [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/README.md): `shut_down_children`'s termination phase, and `ShutdownTerminations`.
- [`tddy-cli-sessions`](../../../packages/tddy-cli-sessions/README.md): which held mains are terminated (tmux-run ones are not), and `kill_all`'s place after the phase.
- [`tddy-agent-launch`](../../../packages/tddy-agent-launch/README.md): `StopCause::Shutdown`.
- [`tddy-desktop`](../../../packages/tddy-desktop/README.md): `QUIT_DEADLINE` derived from the configured grace and budget.
- Repo root: `install` (unit `TimeoutStopSec`), `supervisor.yaml.production` (`shutdown_grace_secs`), `scripts/package-deb.sh` (unit `TimeoutStopSec`).

## Related Feature Documentation

- [PRD-2026-12-09-hard-stop-shutdown-tasks.md](../../ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-shutdown-tasks.md)

## Summary

Today a daemon shutdown cancels every PTY task. Each cancel sends SIGTERM and SIGKILL back to back (`tddy-pty/src/runtime.rs:221-226`), so no agent gets time to exit cleanly. `kill_all` then waits 5 s for pids that are already dead. Desktop bounds the quit at 10 s.

After this change, shutdown **issues a termination task** (n1's, `stop_cause = shutdown`) for every agent that dies with the daemon: PTY mains, process tabs and sandbox runners. It waits for all of them concurrently, and only then runs today's `kill_all` and jail stops. tmux-run agents are **left running**, as today, and are re-attached at the next start.

The headless daemon logs its progress and is bounded by its unit's stop timeout. Desktop's quit deadline becomes `grace + capture budget + slack` until n5 replaces it with the dialog.

## Responsibility

- `StopCause::Shutdown` (a new variant of n1's enum).
- `ShutdownTerminations` (`tddy-session-lifecycle::connection_service::svc_shutdown_terminations`):
  - The task handles shutdown issued, with `tasks()`, `wait_all()` and `remaining()`.
  - The selection rule is a pure function, `sessions_to_terminate_at_shutdown(&[ShutdownCandidate])`. A `ShutdownCandidate` is a `session_id` plus a kind: `PtyMain`, `TmuxRunMain`, `ProcessTab` or `SandboxRunner`.
  - It is returned by `DaemonSessionHost::begin_shutdown_terminations()`.
  - `shut_down_children` calls it first and awaits `wait_all()`, logging `shutdown: N termination task(s) still running: <session ids>` every 5 s while it waits.
- Which held agents are terminated: every main in `CliSessionManager` that is **not** tmux-run, every process tab, and every sandbox runner. Bash tabs are left to `kill_all`, as today.
- `kill_all`, sandbox, tab-jail and workspace-jail stops run **after** the termination phase, unchanged.
- Desktop: `QUIT_DEADLINE` becomes `quit_deadline(&SessionStopConfig)` = `grace + capture budget + 10 s`.
- Units and config:
  - `supervisor.yaml.production` `shutdown_grace_secs: 55`;
  - the supervisor unit's `TimeoutStopSec=70`;
  - the per-user unit and the `.deb` unit set `TimeoutStopSec=70` explicitly (systemd's default of 90 is enough, but it is not visible).

## Boundaries

This node does **not**:
- show anything to the operator during a Desktop quit, or offer Force quit (n5);
- change the termination task, its grace or its capture (n1, n2);
- terminate tmux-run agents at shutdown (operator, 2026-12-09: they keep running);
- change bash tabs' shutdown.

## Placement

**Streak:** `#hard-stop`, n3 of 5.
**Unit:** stack `terminate-task`, position 3 of 5 (n1 · n2 · **n3** · n4 · n5).
**Base:** `feature/hard-stop/freeze-capture` (n2).
**Why stacked:** it issues n1's termination tasks. It sits above n2 only because the stack is linear: its tests do not exercise the capture. With n2 below it, though, a frozen agent at shutdown is also captured.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 terminate-task | `spawn_termination`, `TerminateAgent`, `StopCause`, `SessionStopConfig.grace_secs` | spawns one task per held main with `StopCause::Shutdown` and awaits them all | change the task body, the grace, or how stops other than shutdown are routed |
| n2 freeze-capture | `SessionStopConfig.capture_budget_secs` (and the capture inside the task) | sizes `quit_deadline` and the unit timeouts from `grace + budget` | call or change the capture |

## Draft PR contract

The first push publishes `StopCause::Shutdown`, `ShutdownTerminations` (`wait_all`, `remaining`), `begin_shutdown_terminations` and `quit_deadline`, with `// TODO(shutdown-tasks): implement` bodies. It also carries the failing tests below.

## Green wave

**Wave:** 2 of 3.
**Greenable independently:** not before n1 is green, because its tests run real termination tasks. It does not need n2's behaviour: its stubs exit on SIGTERM or are killed after a 1 s grace, and none of its assertions reads a capture.
**Concurrent with:** n2.
**Blocks:** n5, which drives `ShutdownTerminations` from the dialog.

    n1 ⇒ n2 ⇒ n4      n1 ⇒ n3 ⇒ n5

## Scope

- [ ] Shutdown issues a termination task per non-tmux held main, process tab and sandbox runner, and waits for all of them.
- [ ] Then the existing `kill_all` and jail stops.
- [ ] tmux-run agents survive a shutdown.
- [ ] Progress lines while waiting.
- [ ] Desktop quit deadline from `grace + budget + slack`.
- [ ] Unit stop timeouts and the supervisor's production grace.

## Technical Changes

### State A

`svc_shut_down_children.rs:26-50` runs `kill_all` (cancel each PTY task, which sends TERM+KILL instantly, then `reap_or_kill`'s 5 s), then `sandbox_manager.stop_all()` (immediate SIGKILL of the runners), tab jails, workspace jails, and finally the agent-tool sockets. Desktop `QUIT_DEADLINE = 10s` (`bounded_shutdown.rs:17`). The supervisor unit has `TimeoutStopSec=30` and `shutdown_grace_secs: 20`.

### State B

Every agent gets its SIGTERM and its grace at shutdown, as on any other stop. A frozen one is captured and killed. Everything after the termination phase is as before.

### Delta

Per the Responsibility section.

## Implementation Milestones

- [ ] `begin_shutdown_terminations` issues the right set of tasks (tmux-run mains excluded).
- [ ] `shut_down_children` awaits them before `kill_all`.
- [ ] `quit_deadline` from config, used by `stop_daemon`.
- [ ] Units and production config.

## Green steps

For the implementer, in order, on a green n1 (#1189). n2 (#1192) need not be green: no assertion here reads a capture.

1. **`sessions_to_terminate_at_shutdown`**: keep the first occurrence of each `session_id` whose kind is not `TmuxRunMain`.
2. **`ShutdownTerminations::remaining`**: the tasks whose `status()` is not terminal.
3. **`wait_all`**: `join_all` over each task's `status_watch()` reaching a terminal status. Tick `SHUTDOWN_PROGRESS_INTERVAL`, logging `shutdown: N termination task(s) still running: <ids>` while any remains.
4. **`begin_shutdown_terminations`**:
   - Gather the candidates:
     - each session whose `MAIN_TERMINAL_ID` handle is held: `TmuxRunMain` when the session is tmux-run (its `.session.yaml` names a `tmux_session`, as `terminate_session_dir` already reads), otherwise `PtyMain`;
     - each process tab: `ProcessTab`;
     - each `sandbox_manager` session with a runner: `SandboxRunner`.
   - For each picked session, run n1's `StopTarget::resolve` and `spawn_termination(.., StopCause::Shutdown, ..)` with the configured grace and n2's `CaptureStep`.
   - Never await between spawns: all graces run at once.
5. **`shut_down_children`**: first `self.begin_shutdown_terminations().await.wait_all().await`, then the existing steps, unchanged. `kill_all` now finds dead children and returns quickly, and it still sets `shutting_down` before anything it cancels.
6. **Desktop**: `quit_deadline(stop)` is `stop.grace() + stop.capture_budget() + QUIT_SLACK`. `daemon_host.rs:140` uses it from the hosted daemon's config in place of `QUIT_DEADLINE`. Delete `QUIT_DEADLINE` once nothing uses it.
7. **Units and config**:
   - `supervisor.yaml.production`: `shutdown_grace_secs: 55`, and update its comment;
   - `install`: the supervisor unit's `TimeoutStopSec=70`, and update its comment;
   - set `TimeoutStopSec=70` explicitly on `install`'s per-user unit (line ~1602) and on `scripts/package-deb.sh`'s unit (line ~107);
   - `docs/ft/daemon/systemd-install.md`: change the unit's `TimeoutStopSec=30` to 70.
   - This turns `install_supervisor.rs`'s new test green.
8. **Gates**:
   - `./dev cargo clippy -p tddy-agent-launch -p tddy-session-lifecycle -p tddy-desktop -p tddy-e2e --all-targets -- -D warnings`;
   - `cargo fmt`;
   - scoped `./test`, plus `scripts/package-deb.test.ts` if it pins the unit text.

## Testing Plan

- **Integration** (`tddy-session-lifecycle/tests/shutdown_terminations.rs`, in-process host, grace 1 s). Stubs:
  - one prints `ready`, then on SIGTERM blocks on its stdin until the test releases it, then exits 0. This proves the agent's own handler ran to completion, where today's instant SIGKILL cuts it off;
  - one traps TERM and never exits;
  - a tmux-run main.
- **Unit**: `quit_deadline` arithmetic (`tddy-desktop`), the selection of held agents.
- **Install**: a grep-level check in the existing install test harness, if one covers unit contents. Otherwise it is recorded as a manual check in Validation Results.

## Acceptance Tests

| Test | File |
|---|---|
| `shutdown_lets_an_agent_finish_its_sigterm_handler_before_anything_is_killed` | `packages/tddy-session-lifecycle/tests/shutdown_terminations.rs` |
| `shutdown_kills_an_agent_that_ignores_sigterm_once_the_grace_has_passed` | same |
| `shutdown_terminates_a_pty_main_and_leaves_a_tmux_run_agent_running` | same |
| `shutdown_terminations_are_tasks_labelled_shutdown_and_all_end_before_shutdown_returns` | same |
| `the_shutdown_terminations_report_which_are_still_running` (the `remaining()` n5's dialog reads) | same |
| `the_supervisor_gives_the_daemon_long_enough_to_end_its_agents_through_their_grace` | `packages/tddy-e2e/tests/install_supervisor.rs` |

A tmux-run agent's survival is already pinned by `a_daemon_shutdown_leaves_a_tmux_run_agent_running` (`claude_cli_tmux_reattach_acceptance.rs`). The tmux test here pairs it with a PTY main, so it fails today: no termination is issued for the PTY main. A naive implementation that also terminated the tmux-run main would fail it too.

The release-gated stand-in is `StandInTemperament::FinishesItsSigtermHandlerWhenReleased` (`held_agents.rs`). Its handler records `TERM`, waits for the test's release file, records `FINISHED` and exits. With that, "the shutdown waited" is the test's own observation, not a timing guess.

Unit tests:

| Test | File |
|---|---|
| the quit deadline is the grace plus the capture budget plus slack | `packages/tddy-desktop/src-tauri/src/bounded_shutdown.rs` |
| a tmux-run main is never issued a shutdown termination | `packages/tddy-session-lifecycle/src/connection_service/svc_shutdown_terminations.rs` |

## Technical Debt & Production Readiness

## Decisions & Trade-offs

These are the operator's decisions, made on 2026-12-09:

- **Shutdown issues termination tasks and waits for them.** A dialog shows the progress (that is n5).
- **The headless daemon waits, bounded by the unit's stop timeout.**
- **tmux-run agents keep running.**

Planner choices, approved by the operator with the pass-1 drafts on 2026-12-09:

- **The supervisor's change is to `supervisor.yaml.production`, not its default.** The supervisor's 20 s default is pinned by `defaults_the_shutdown_grace_to_twenty_seconds` and serves other children too. Only the production file, which declares the daemon child, is raised.
- **Bash tabs keep `kill_all`.** They are not agents, and none froze.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

**Red state, 2026-12-09.** These runs are scoped and on macOS. Every new test fails on `todo!()` or on the missing shutdown termination, and the existing tests in the touched targets pass.

| Target | New, failing | Existing, passing |
|---|---|---|
| `tddy-session-lifecycle --test shutdown_terminations` | 5. The agent never records `TERM` (today's instant SIGKILL cuts the handler off); no `shutdown` task; `remaining()` is `todo!()` | — |
| `tddy-session-lifecycle --lib svc_shutdown_terminations` | 1 | — |
| `tddy-desktop --lib bounded_shutdown` | 1 (`quit_deadline`) | 2 |
| `tddy-e2e --test install_supervisor` | 1 (the installed `shutdown_grace_secs: 20` is below a stop's 50 s worst case) | 32 |
| `claude_cli_tmux_reattach_acceptance a_daemon_shutdown_leaves_a_tmux_run_agent_running` | — | 1 |

`StopCause::Shutdown`'s label is surface: `every_stop_cause_has_its_own_label` passes. Scoped clippy (`-p tddy-agent-launch -p tddy-session-lifecycle -p tddy-desktop -p tddy-e2e --all-targets -- -D warnings`) is clean, except for master's existing unused import in `tddy-session-activity/src/session_deletion.rs:10`, which the run allowed. `cargo fmt --check` is clean.

## TODO

- [x] Record initial discovery (`2026-12-09-hard-stop-shutdown-tasks-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved by the operator, 2026-12-09)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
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
