# 2026-12-11 — Quitting Tddy Desktop shows the termination tasks still running, with Force quit

**Type:** Feature
**PR:** [#1199](https://github.com/uppin/tddy-coder/pull/1199) (`#hard-stop` 5/5)
**Scope:** `tddy-desktop` (quit flow state machine, Tauri glue, daemon host split),
`tddy-tauri-web` (shutdown progress bridge), `tddy-web` (shutdown dialog), `tddy-session-lifecycle`
(`shut_down_children` tail split), `tddy-daemon` (post-host child shutdown)
**Shipped state:** [quitting shows the shutdown](../ft/desktop/tddy-desktop-tauri.md),
[quitting Tddy Desktop](../../../packages/tddy-desktop/docs/quit.md)

After #1194, a Desktop quit waits up to `grace + capture budget + slack` (50 s by default) for its
termination tasks, with no sign of what it is waiting for. The quit is now intercepted and the
shutdown runs off the UI thread. While it runs, a shutdown dialog shows a progress bar with "N of
M agents stopped" and an expandable list of the tasks still running — each row its session's label
and the task's current step. The app exits by itself once every task has ended; with no agent
running the quit is immediate and no dialog is shown. Force quit (the dialog's button, or a second
Cmd+Q) cancels every remaining termination task — each cancel SIGKILLs its agent at once through
#1189's semantics — and then the app exits. A SIGTERM to the app goes through the same flow, and
`quit_deadline` stays as the outer bound.

`QuitFlow` is the pure decision of what each request does (`Idle` → `Stopping` → `Exiting`);
`drive_quit` starts the terminations, reports `ShutdownProgress { total, remaining }` on every task
status change, and finishes with `shut_down_the_rest` — the tail split out of
`shut_down_children`, which keeps its behaviour. The Tauri glue holds the first `ExitRequested`,
spawns the quit, emits each report as `tddy://shutdown-progress`, and exits on
`TerminationsEnded`. The page side decodes the event (`decodeShutdownProgress`, snake_case to
camelCase, anything else refused) and renders `ShutdownDialog` outside the auth gate.

No backlog entries resolved: the `## Prerequisites` records stay as written (the single-process
daemon entry is touched, not fixed; `tddy-desktop` carries no `code-issues` scan, which is not the
same as clean). Code issues: no open record in any touched package measures a file this PR
changed, and the file-length gate reports nothing at or over 500 production lines — nothing to
delete, narrow, or reopen.

Validation (2026-12-11, scoped, macOS, on `a1d7e6a6b` over
`origin/feature/hard-stop/freeze-watchdog` `0540e6133`): `cargo fmt --check` clean; `tddy-desktop`
61 + 8 + 27 + 3 pass, 0 fail (incl. the 3 `quit_flow_terminations` acceptance tests);
`tddy-session-lifecycle --test shutdown_terminations` 5 pass (the split is behaviour-preserving);
`tddy-tauri-web bun test src` 19 pass, `tsc --noEmit` clean; `tddy-web bun test src` 196 pass;
`ShutdownDialog.cy.tsx` 3 pass. Scoped clippy reports only trunk's two pre-existing
toolchain-1.99.0 lints (`tddy-limits` `fetch_update`, `tddy-task` `double_must_use`, both in crates
outside this diff — the same two n4's wrap recorded); zero hits in this PR's files.

Not run: the manual quit of a built app with a frozen stand-in agent (needs a bundled app). Post-wrap
next step for the operator.
