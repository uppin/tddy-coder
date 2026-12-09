# Changeset: quitting Tddy Desktop shows the termination tasks still running, with Force quit

**Date**: 2026-12-09
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — three packages (`tddy-desktop` Rust, `tddy-tauri-web`, `tddy-web`), a Tauri event/command bridge, quit ordering on the UI thread (prevent exit, run the shutdown off it, exit when done or forced)
**Base**: `feature/hard-stop/freeze-watchdog` (n4) — flattened; the real dependency is n3

## Initial Discovery

[2026-12-09-hard-stop-quit-dialog-initial-discovery.md](./2026-12-09-hard-stop-quit-dialog-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| [2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md](../todo/2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md) | ⚠ **During.** The daemon runs inside the app's own process, so the quit must keep the event loop alive while the shutdown runs on the async runtime. Today `stop_daemon` blocks the UI thread (`daemon_host.rs:139`). This node moves the shutdown off the UI thread. |
| `packages/tddy-desktop` (no `docs/code-issues/` directory) | ℹ Not analyzed, which is not the same as clean. |

## Affected Packages

- [`tddy-desktop`](../../../packages/tddy-desktop/README.md):
  - `src-tauri/src/quit_flow.rs` (new): intercepts `RunEvent::ExitRequested`, starts n3's shutdown terminations, emits progress and exits when they end or on Force quit;
  - `daemon_host.rs`: `stop_daemon` is split into begin, wait and force;
  - `lib.rs`: the run loop.
- `tddy-tauri-web`: `shutdownProgress.ts`, the bridge with `SHUTDOWN_PROGRESS_EVENT`, `FORCE_QUIT_COMMAND` and `thisAppsShutdown()`.
- [`tddy-web`](../../../packages/tddy-web/README.md): `src/app/shutdown/ShutdownDialog.tsx`, mounted by the app shell under Tauri only.

## Related Feature Documentation

- [PRD-2026-12-09-hard-stop-quit-dialog.md](../../ft/desktop/1-WIP/PRD-2026-12-09-hard-stop-quit-dialog.md)
- [Tddy Desktop (Tauri)](../../ft/desktop/tddy-desktop-tauri.md)

## Summary

After n3, a Desktop quit waits up to `grace + capture budget + slack` (50 s by default) for its termination tasks, with no sign of what it is waiting for. After this change, the quit shows a **shutdown dialog**:

- a progress bar, and "N of M agents stopped";
- the tasks still running, in an expandable list: each session's label and the task's current step (waiting for exit, capturing, killed);
- **Force quit**, which cancels every remaining termination task, so each agent is SIGKILLed at once (n1's cancel semantics), and then exits.

The app exits by itself as soon as every task has ended. With no agent running, the quit is immediate and no dialog is shown.

## Responsibility

- `quit_flow.rs`:
  - `QuitFlow`, a state machine: `Idle` → `Stopping { tasks }` → `Exiting`;
  - on the first `ExitRequested`: `api.prevent_exit()`, `begin_shutdown_terminations()` (n3) on the async runtime, and progress emitted on every task status change;
  - when they have all ended: the rest of `shut_down_children`, then `app.exit(0)`;
  - on a second `ExitRequested` (Cmd+Q again) or the Force quit command: cancel every task, wait for them (each ends within milliseconds once cancelled), then exit.
- `stop_daemon` no longer blocks the UI thread. n3's `quit_deadline` stays as the outer bound, in case the page never answers.
- Tauri command `tddy_force_quit` and event `tddy://shutdown-progress { total, remaining: [{ session_id, label, task_id, step, elapsed_ms }] }`.
- `tddy-tauri-web` `thisAppsShutdown()`: subscribe to progress, and `forceQuit()`.
- `ShutdownDialog`: rendered while progress events arrive. The list collapses by default and expands on click. It has a Force quit button and is not dismissable.
- The SIGTERM path (`exit_on_sigterm`) goes through the same flow.

## Boundaries

This node does **not**:
- change which agents shutdown terminates, or the grace (n1, n3);
- add a dialog to the web dashboard served by a headless daemon;
- show captures (a todo from n2).

## Placement

**Streak:** `#hard-stop`, n5 of 5.
**Unit:** stack `terminate-task`, position 5 of 5 (n1 · n2 · n3 · n4 · **n5**).
**Base:** `feature/hard-stop/freeze-watchdog` (n4).
**Why stacked:** it drives n3's `ShutdownTerminations` and n1's cancel-as-kill. It sits above n4 only because the stack is linear.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n3 shutdown-tasks | `begin_shutdown_terminations()`, `ShutdownTerminations::{wait_all, remaining}`, `quit_deadline` | starts the terminations on quit, reports `remaining()` as progress, keeps `quit_deadline` as the outer bound | change which agents are terminated, or the order of the shutdown phases |
| n1 terminate-task | cancelling a termination task SIGKILLs at once; each task's log step | Force quit cancels every remaining task; the dialog shows each task's step | change cancel semantics or the task body |

## Draft PR contract

The first push publishes:

- `QuitFlow` and its states, plus the progress payload type, with `// TODO(quit-dialog): implement` bodies;
- the event and command names, `thisAppsShutdown()` and `ShutdownDialog` (rendering nothing yet);
- the failing tests below.

## Green wave

**Wave:** 3 of 3.
**Greenable independently:** not before n3 is green. Its Rust tests drive real `ShutdownTerminations`. The web component tests feed the bridge fake progress events and need nothing.
**Concurrent with:** n4.
**Blocks:** nothing.

    n1 ⇒ n2 ⇒ n4      n1 ⇒ n3 ⇒ n5

## Scope

- [ ] The quit is intercepted and the shutdown runs off the UI thread, exiting by itself when the tasks end.
- [ ] Progress events, and a dialog with progress, the remaining count, an expandable task list and Force quit.
- [ ] Force quit and a second Cmd+Q both SIGKILL the remaining agents (by cancelling their tasks), then exit.
- [ ] No dialog when no agent is running.
- [ ] SIGTERM goes through the same flow.

## Technical Changes

### State A

- `lib.rs:133-137`: `RunEvent::Exit` → `stop_daemon`. That function blocks the UI thread on `shut_down_within(QUIT_DEADLINE, …)` (`daemon_host.rs:132-150`), and nothing is shown while it waits.
- `exit_on_sigterm` calls `app.exit(0)`.
- The page has `tddy-tauri-web` bridges for events and commands (`nativeFileDrop.ts` is the pattern).

### State B

The quit shows what it is waiting for, finishes as soon as nothing is left, and can be forced.

### Delta

Per the Responsibility section.

## Implementation Milestones

- [ ] `QuitFlow` unit tests pass (begin, progress, all done → exit, force → cancel all → exit, second request → force).
- [ ] Shutdown runs off the UI thread.
- [ ] Bridge + dialog.
- [ ] SIGTERM path.

## Testing Plan

- **Rust** (`tddy-desktop/src-tauri/src/quit_flow.rs` tests): `QuitFlow` over a fake `ShutdownPort` (begin / remaining / cancel_all) and a paused clock.
- **Rust integration** (`tddy-desktop/src-tauri/tests/quit_flow_terminations.rs`): `QuitFlow` against a real `DaemonSessionHost` with a stub agent that ignores SIGTERM and a 60 s grace. Force quit ends it at once.
- **Web**: a Cypress component spec for `ShutdownDialog`, driven by a fake `thisAppsShutdown()` bridge. `bun test` for the bridge's event decoding.
- **wdio e2e**: not added. It needs a built app and a frozen agent. This is recorded as a manual check in Validation Results.

## Acceptance Tests

| Test | File |
|---|---|
| `a_quit_with_running_agents_waits_for_their_termination_tasks_then_exits` | `packages/tddy-desktop/src-tauri/tests/quit_flow_terminations.rs` |
| `force_quit_kills_every_remaining_agent_at_once_and_exits` | same |
| `a_second_quit_request_forces_the_quit` | same |
| `a_quit_with_no_running_agent_exits_at_once` | same |
| `the shutdown dialog shows progress, the remaining count and an expandable task list` | `packages/tddy-web/cypress/component/ShutdownDialog.cy.tsx` |
| `Force quit asks the app to force the quit` | same |

Unit tests:

| Test | File |
|---|---|
| `QuitFlow` transitions | `packages/tddy-desktop/src-tauri/src/quit_flow.rs` |
| the progress event decodes into the dialog's rows | `packages/tddy-tauri-web/src/shutdownProgress.test.ts` |

## Technical Debt & Production Readiness

## Decisions & Trade-offs

These are the operator's decisions, made on 2026-12-09:

- **The dialog shows progress, the tasks remaining and an expandable list, with Force quit.**
- **Force quit SIGKILLs now, then exits.**

Planner choices, approved by the operator with the pass-1 drafts on 2026-12-09:

- **A second Cmd+Q forces the quit.** That is the platform convention for an app that is shutting down.
- **No dialog when there is nothing to wait for**, so an ordinary quit stays instant.
- **n3's `quit_deadline` stays as the outer bound.** A page that never loads must not leave the app quitting forever. The tasks themselves end within `grace + budget`.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

## TODO

- [x] Record initial discovery (`2026-12-09-hard-stop-quit-dialog-initial-discovery.md`)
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
