# Quitting Tddy Desktop

The application's process hosts the daemon, so quitting it stops the daemon too. The first quit
request (`RunEvent::ExitRequested`, a second Cmd+Q, or SIGTERM) is held (`api.prevent_exit()`) and
the shutdown runs **off the main (UI) thread**: `daemon_host::begin_quit` spawns `quit_flow::drive_quit`
on the async runtime, which starts the daemon's shutdown terminations and reports each change of
what remains to the page. The app exits by itself once every termination has ended. A quit with
nothing running exits at once, with no dialog.

While the shutdown runs, the page shows a **shutdown dialog** (`ShutdownDialog`, mounted once by
the app shell, outside the auth gate): a progress bar with "N of M agents stopped" and an
expandable list of the tasks still running — one row per task with its session label and current
step (the task log's latest line: waiting for exit, capturing, killed). The dialog cannot be
dismissed; the quit is what ends it.

**Force quit** (`tddy_force_quit` command, and a second Cmd+Q, the platform convention for an app
that is shutting down) cancels every remaining termination task. Each cancel SIGKILLs its agent at
once, so what remains ends within milliseconds, and then the app exits. The decision of what each
request does is the pure state machine `QuitFlow` (`Idle` → `Stopping` → `Exiting`); the Tauri glue
only connects it to the run loop, the `tddy://shutdown-progress` event (`ShutdownProgress { total,
remaining: Vec<ShutdownTaskRow> }`) and the Force quit command.

The whole quit stays bounded: `bounded_shutdown::shut_down_within` wraps `drive_quit` at
`quit_deadline(&session_stop)` — the hosted daemon's stop grace, plus the capture budget, plus
`QUIT_SLACK` (10 s). Past the deadline the process exits anyway and logs it. On the `Exit` event
itself `stop_daemon` only aborts the runtime tasks and returns at once; blocking there is what
held the window "not responding" behind a saturated blocking pool.

Exiting without waiting loses nothing that matters: tmux-run agents outlive the daemon by design, and
the next start re-attaches them.
