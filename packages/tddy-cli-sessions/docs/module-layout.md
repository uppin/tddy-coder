# `tddy-cli-sessions`: module layout

The daemon's CLI session PTY runtime: PTY-hosted `claude`, `cursor` and every other registered CLI harness's sessions (`opencode`, `muse`, `warp`) and their terminals. About
**3.0k production lines** in 17 modules (2026-11-03); no function over 100 lines. It depends on neither
`tddy-session-split`, `tddy-agent-launch` nor `tddy-session-agents`.

| Module | Holds |
|---|---|
| `cli_session_manager.rs` | `CliSessionManager`, the PTY session manager over the `Tasks` port its caller hands in; the struct, `ControlLeaseInfo` and the per-session exposure record |
| `cli_session_manager/pty_handle.rs` | `PtyHandle`, `send_input` |
| `../api` | the interface, `tddy_cli_sessions::api`: the `MainTerminals` and `SessionTerminal` ports, `RenderedMain` and `ExitHook` — what another module spawns, watches and records a session's main terminal through |
| `cli_session_manager/main_terminals.rs` | the ports' implementations, on `CliSessionManager` and `PtyHandle` |
| `cli_session_manager/control_lease.rs`, `argv.rs`, `launch.rs`, `pty_spawn.rs`, `relaunch.rs`, `terminals.rs`, `exposed_terminals.rs` | `impl CliSessionManager` blocks: the control lease, the argv a spawn builds, launch, the PTY spawn, relaunch, the local terminals, and the exposure of a session's terminal through a `TerminalExposure` (`ensure_exposed_terminal`, single-flight per session: each recorded terminal carries its own gate, held across the join, while the registry's lock is taken only to read and to write the record, so a slow join to one session holds up neither another session's join nor any other registry access) |
| `cli_session_manager/pty_terminal_service.rs` | `pty_terminal_service(handle)`: serves `terminal.TerminalService` against a PTY handle, built from `tddy-rpc` types only, so any transport can host it. Every open starts with a snapshot frame taken under the capture lock (`tddy_terminal_rpc::api::snapshot_and_subscribe`), then live frames stamped with contiguous offsets; a `request_snapshot` after the opening message, or a lagged receiver, re-takes the snapshot at a new sequence point. No raw replay and no `trigger_redraw` — `PtyHandle::trigger_redraw` remains for the host's legacy bridge |
| `cli_session_manager/main_launch_claim.rs` | `claim_main_launch(session_id) -> Result<MainLaunchClaim, MainLaunchRefusal>`: one (re)launch of a session's `main` at a time. The session id is inserted into the manager's set **before the first await**, so two claims polled together are decided by which is polled first; `Launching` while another claim is held, `Running` when `main` is registered. `MainLaunchClaim` releases on drop, so a failed or cancelled launch never leaves the session unlaunchable. Taken by `tddy-agent-launch`'s host resume |
| `cli_session_manager/main_exit.rs` | The one line logged when a session's `main` ends: `MainExitWatch { pid, started }` is taken at spawn and `log_main_exit` writes `main exited: session=<id> pid=<pid> outcome=<exit code / signal / stopped by the daemon> ran=<s>s` at `info` (a failure or non-zero exit at `warn`, target `tddy_daemon::claude_cli_session`) |
| `cli_session_manager/agent_end.rs` | The announcement that a session's agent ended (`#activity-wake` 1/3): `AgentEnd { session_id, os_user, outcome, exit_code, cause }` on the manager's broadcast channel (`AGENT_END_CAPACITY`), taken with `CliSessionManager::agent_ends()`. The two announcing sites: `spawn_terminal_cleanup` via `DetachWatch::main_ended` (a main classified `AgentEnded`; a PTY-run main with `outcome_of(status)` and its exit code, a tmux-run main — whose status is its client's, not its agent's — as `exit code unknown` with no code) and the detach watcher's `Ok(false)` arm (a detached agent whose tmux session is gone: `exit code unknown`, no code). A tab and a tmux client ending while its agent lives announce nothing. `cause` (`AgentEndCause`) names what ended the agent: `Exited` on its own, `Stopped` when a stop cancelled it (`TaskStatus::Cancelled`), `Shutdown` when `kill_all` did — the manager sets a shutdown flag before cancelling, and the announcing cleanup reads it; the watcher's ends are always `Exited`. The same module announces a session's main agent **starting**: `AgentStart { session_id, os_user }` on `agent_starts()`, sent by the spawn where a main registers — a spawn, a resume and a re-attach all register their main through `spawn_tool_on` |
| `process_start.rs` | when a process started (`#tab-hygiene`, `#tab-hardening` 2/4): `ProcessStart` (whole seconds since the Unix epoch, `from_epoch_secs` / `epoch_secs`) and `process_start(pid) -> Option<ProcessStart>` through `sysinfo`, the same on macOS and Linux. Two readings of one process are equal; a pid whose reading changed names another process |
| `tmux.rs` | the host's tmux, everything **run as the session's OS user** through a `tddy_spawn_api` `UserProcesses` runner, installed once with `set_user_runner` by the session host when it is built (with none installed a tmux run is a `TmuxError` saying so): `tmux_binary` (`TDDY_TMUX_BINARY`, else `tmux`), `tmux_attach_argv` (`-T clipboard attach-session -t =<name>`), `tmux_session_name` (the `tmux-new` tab's name validation), `agent_tab_tmux_session_name(session_id, terminal_id)` (`tddy-<session id>-<terminal id>` for a tmux-wrapped agent tab, separators replaced as for the main's), `list_tmux_sessions_with_runner` + `parse_list_sessions` ("no server running" is `[]`), `ensure_reachable` (refuses a user this daemon cannot become), `ensure_reachable_here` / `ensure_reachable_on` (what a tmux tab asks: on a supervised host — a brokered runner set — every user is reachable, since the supervisor runs their tmux and client or refuses a user it does not map; otherwise `ensure_reachable`); the option argv builders (`allow_passthrough_args` on a window, the server's `set-clipboard` read and upgrade — `show_set_clipboard_args` / `parse_set_clipboard` / `set_clipboard_needs_enabling` / `set_clipboard_on_args`), the runner (`set_user_runner`, `run_tmux_as_user` — brokered exit codes rebuilt as `(code & 0xff) << 8` with stderr forwarded, so "no server running" stays an empty list), and `TmuxError` |
| `tmux/session.rs` | the tmux session operations, re-exported from `tmux`: `start_agent_tmux_session` (creates the session with tddy's options through `tmux/session_options.rs` — with `remain_on_exit`, the `remain-on-exit` option rides the same tmux invocation as the agent's `new-window` (`new-window … ; set-option … remain-on-exit on`), so an agent that exits at once still leaves its pane — then returns the agent's pid: the pane's, or with `remain_on_exit` the one the pane recorded, waited for up to 30 s; a pane that ends without recording one is a failed start and its tmux session is killed; the pane's environment — the user's `HOME`/`PATH` under the session env (`tmux.rs::pane_environment` merges a launch `PATH`, such as a session `bin` dir, ahead of the pane default instead of replacing it) — goes through `tmux/pane_env.rs`: a fresh `0600` file under `<session dir>/tmux-env/` (`0700`), both handed to the session's OS user when the daemon is another, written as shell-quoted `export K='v'` lines; the pane runs `/bin/sh -c '. "$1"; rm -f -- "$1"; shift; exec "$@"' sh <file> <argv>`, so no value is on any argv; a failed start removes the file), `enable_tmux_clipboard` (`allow_passthrough_args` on the session's window, the server's `set-clipboard` upgraded from the default `external` to `on` unless explicitly `off`; a failure is logged by the start, never fatal), `kill_tmux_session` (an absent session or server is not an error), `tmux_session_alive` / `tmux_session_lives`, `pane_pid` (`=<name>:`; the agent's pid: `@tddy_agent_pid` when the pane has it, else `#{pane_pid}`), `pane_pid_and_start` (that pid and its `ProcessStart`, read together so a later signal can first check the pid still names the same process), `kill_tmux_session_logged(os_user, name, why)` (the one blocking-pool kill for a caller that is already failing or closing: a failure is logged saying why, never returned), `start_agent_tmux_session_via_shell` (both take the `AgentTmuxStart` itself; this one is the same start with the pane's environment file written by the user through their shell — `$XDG_RUNTIME_DIR` or `~/.tddy/run/tddy-pane-env` — for a daemon that may not chown), and `AgentTmuxStart { fs, os_user, name, worktree, session_dir, env, argv, remain_on_exit }.start(users_shell)`, the one choice between the two: the user's shell when supervised, this host on the blocking pool otherwise. The tmux-run main start, the tmux-wrapped agent tab and the roster relaunch all start through it |
| `tmux/session_options.rs` | the options every tmux session **tddy creates** carries, so the wheel works inside tmux as it does without it: `TDDY_TMUX_HISTORY_LIMIT` (10,000 lines) and `TDDY_BOOT_WINDOW` (`tddy-boot`); the argv builders `mouse_on_args` / `history_limit_args` (`set-option -t =<name>: …`); `tddy_session_creation_steps` — the session is born on the placeholder window (tmux applies `history-limit` only to panes created after it is set), given the two options, then given the window that runs the command, and the placeholder killed; `create_tddy_tmux_session` runs the steps as `os_user` and ends the half-made session when a later step fails; `ensure_tmux_new_tab_session` creates the session with the options only when none lives and answers whether it did — a tmux-new tab attaches with `tmux_attach_argv` instead of `new-session -A`, whose create-or-attach cannot tell the two apart. A session tddy did not create is never changed |
| `tmux/pane.rs` (re-exported) | the kept pane: `kept_pane_command` / `KEPT_PANE_SCRIPT` (what it runs: a shell that sources the environment file, runs the agent as its child — which records its own pid as the pane option `AGENT_PID_OPTION`, `@tddy_agent_pid`, before it `exec`s the argv — and then ends only on the terminal's answer to `ESC [ 6 n`, because tmux drops output it has not read when a pane's process exits), `remain_on_exit_args`, `capture_pane_args` / `capture_final_screen` (`capture-pane -p -S - -t =<name>:`), `PaneState` / `pane_state` (`#{pane_dead}`; tmux 3.6a answers an absent session with success and no output, read as `SessionGone`). Lives here, below `tddy-agent-launch` and `tddy-session-lifecycle`, so both use it |
| `tmux_location.rs` | the `TmuxLocation` port (`#target-reconnect` 1/3): where a tmux session lives and how a terminal reaches it — `describe`, `session_lives` (`Err(TmuxUnreachable)` = could not tell, never read as gone), `attach_client` (a `TmuxClient { argv, env, run_as, exit_code_in_output }` attached to exactly one session, never creating one), `kill` (already gone is `Ok`). `HostTmux { os_user }` wraps the host helpers (`tmux_session_lives` on the blocking pool, `tmux_attach_argv`, `kill_tmux_session`). `FakeTmuxLocation` (test / `test-support`) is an in-memory location recording probe instants. `WatchBackoff` is the detach watcher's probe cadence over a location. The target adapter lives in `tddy-agent-launch` (node 2/3) |
| `cli_session_manager/tmux_main.rs` | `attach_main_to_tmux(session_id, worktree, os_user, kind, name)`: the session's **main** terminal as a tmux client of the agent's tmux session — `attach_terminal_to_tmux` for `MAIN_TERMINAL_ID` |
| `cli_session_manager/tmux_terminal.rs` | any terminal of a session as a tmux client (`#session-liveness` 2/4): `attach_terminal_to_tmux(session_id, terminal_id, kind, worktree, os_user, tmux_session)` and `reattach_terminal(…)` are the host delegates of `attach_terminal_at_location(…)` / `reattach_terminal_at_location(…)`, which build the client from a [`TmuxLocation`](#tmux-location) (`attach_client`), spawn it as the client's `run_as`, recorded with `tmux_session = Some(_)`; a re-attach stops the terminal's detach watcher and returns a terminal already attached to that tmux session as it is, so a second re-attach adds no second client |
| `cli_session_manager/recorded_terminals.rs` | `start_terminal_under_id(session_id, terminal_id, worktree, RecordedTerminal::{Shell { shell_path }, Agent { kind, argv }}, os_user)`: a terminal started under the id its roster recorded, refused for `main` (restored by its own resume path) and for an id already live; `start_terminal` and `start_agent_terminal` mint an id and call it. `os_user` is the session's: it goes to `spawn_tool` as the main terminal's does, so on a supervised host a cross-user tab is the supervisor's to spawn (`supervised_pty_backend_for`), and a root daemon drops to the user; `None` (the in-process coder, tests) runs it as this process. `tab_rosters()` is the daemon's one roster writer |
| `tab_roster_store.rs` | `TabRosterStore`: the **single writer** of every session's `tabs.yaml` (`tddy_changeset::tab_roster`) — `record(session_dir, TabEntry)` replaces an entry of the same terminal id, `forget(session_dir, terminal_id)` removes one; each is a read-modify-write under one lock per session directory, and an unchanged roster is not rewritten. Held by `CliSessionManager`, so there is one per daemon |
| `cli_session_manager/tmux_exit_hook.rs` | the exit-hook source of a tmux-run main (`#tmux-agent` 3/3): `run_exit_hook_on_agent_exit(session_id, os_user, name, hook)` starts a watcher polling `pane_state` every `EXIT_HOOK_POLL_INTERVAL` (1 s); once the agent has exited it runs the hook on `capture_final_screen` as the session's pending exit (so `exit_hook_settled` waits on it), then kills the tmux session. One watcher per session (`ExitHookWatchers`); `kill_all` closes the registry and aborts the watchers still polling — never a hook already running. `exit_hook_capture(MainExit, final_screen)` reads the pane only on `AgentEnded` |
| `cli_session_manager/tmux_reattach.rs` | a tmux-run agent outliving its client (`#tmux-agent` 2/3): `classify_main_exit(tmux_session, probe) -> MainExit` (`ClientOnly` when the recorded tmux session is alive, `AgentEnded` otherwise; a PTY-run main never probes) and `classify_ended_main` (the probe on the blocking pool; one that does not finish is `ClientOnly`, so nothing is torn down on a guess); `reattach_main(session_id, os_user, name, worktree, kind)` — `reattach_terminal` for `main`; `has_managed_workflow`; and the **detach watcher** `DetachWatch` (per terminal: `for_terminal(terminal_id)`; the watcher registry is `session → terminal → watcher`, and `settling` holds `(session, terminal)` pairs, so a main and each tmux-wrapped tab are watched on their own — a tab's watcher drops no session state and announces no agent end when its tmux session goes): `main_ended` for an `AgentEnded` main drops the managed workflow and the exposure; for a `ClientOnly` main `hold_detached_agent` starts a watcher polling `tmux_session_alive` every `DETACH_WATCH_INTERVAL`, 10 s, `with_detach_watch_interval` for tests, which runs the same cleanup once the tmux session is gone. The watcher probes through the run's `TmuxLocation`: while the location cannot be asked it backs off exponentially from `DETACH_WATCH_INTERVAL` to `DETACH_WATCH_MAX_INTERVAL` (5 min), and after `DETACH_UNREACHABLE_GRACE` (15 min) of consecutive unreachability it releases its hold — the session no longer counts as live — without announcing an agent end or dropping state, and keeps probing at the cap (`WatchBackoff` in `tmux_location.rs`). A probe that cannot be asked classifies as `ClientOnly`, never as gone (a refused host probe no longer drops state). The watcher takes the session over **before** the client's terminal leaves the index, and `settling` / `settled` hold the session from the client's end until its agent has been classified, so a live-set read never finds a live agent held by neither. The watcher registry is closed by `kill_all`, so the clients a shutdown cancels start no watcher. A close's `stop_session_unheld` (`terminals.rs`) marks the session unheld in the same registry — `begin_unheld_stop` stops its watchers with `stop_all_of` and inserts the mark, and both the hold (`start`) and the settling insert (`settling`) refuse a session so marked, so the clients a close cancels leave it held by nothing; a main registering for the session again clears the mark (`end_unheld_stop`). The main-exit classification (`classify_main_exit`, `classify_ended_main`, `MainExit`, the `TmuxRun` impl) lives in `tmux_reattach/main_exit.rs` since the 2026-12-07 bounds-sweep split |
| `cli_session_manager/reattach_outcome.rs` | the end of one main-terminal re-attach attempt: `ReattachOutcome` (`Reattached`, `AlreadyAttached`, `Skipped(ReattachSkip)`) with `ReattachSkip` naming why nothing was attached (`InvalidSessionId`, `UnreadableRecord`, `NotTmuxRun`, `TmuxSessionGone`, `TmuxProbeFailed`, `NoSessionType`, `AgentUnresolved`, `AttachFailed`, `AgentEnded` — the session's [agent-run record](../../../ft/daemon/session-liveness.md#the-agent-run-record) says its agent ended, `Closed` — its worktree was removed by a close); `CliSessionManager::announce_reattach` logs it at `info` under `tddy_cli_sessions::reattach` and broadcasts a `ReattachFinished { session_id, outcome }` (`REATTACH_CAPACITY`), taken with `reattach_finished()` — so a caller waits on the outcome instead of polling its effects |
| `session_toolcall.rs` | the per-session toolcall listener and the managed-workflow wiring for claude-cli sessions: a `WorkflowController` positioned at the recipe's start goal behind a per-session `transition` handler, and `ManagedWorkflow` |

The argv of every spawn comes from the [CLI harness registry](../../tddy-agent-backend/docs/architecture.md#cli-harnesses-cli_harness):
`build_claude_argv` and `build_cursor_argv` delegate to the `claude-cli` and `cursor-cli` descriptors'
`argv` (byte-identical to the builders they replaced — `tests/cli_harness_parity.rs`), and
`launch_cli_harness(harness, session_id, worktree, &CliLaunch, HarnessLaunchExtras { args, env, on_exit })`
spawns any registered harness, its route's arguments (`args`) after the descriptor's argv and its route's
environment (`env`) on the child.

## Which sessions are live

`live_agent_sessions()` (`terminals.rs`) returns the sessions this manager holds a live **agent** for
as a `tddy_daemon_kernel_api::api::live_sessions::LiveSessions` snapshot: every session with a terminal that
still resolves and is either the `main` terminal or of an agent's kind — not `"bash"`, not `"tmux"` —
plus every session a detach watcher holds. A terminal resolves only while its PTY is registered, so an
agent that exited, or a tab stopped, leaves the set. `CliSessionManager` implements `HeldSessions`
(`live_sessions`, `stop_session`) for surfaces that are handed the daemon's processes through the port.
See [Session liveness](../../../docs/ft/daemon/session-liveness.md).

## tmux terminals

`start_tmux_terminal(session_id, worktree, os_user, argv, tmux_session)` (`terminals.rs`) spawns a
tmux client — the argv the daemon's roster built — through `spawn_tool` with `os_user: Some(_)`, so it
runs as the session's OS user and reaches that user's own tmux server. It is the only started terminal
that is not the daemon user. Its kind is `"tmux"` (`tddy_terminal_rpc::service::TMUX_KIND`), and the
tmux session name is recorded on `PtyHandle::tmux_session` and on the terminal's index entry, so a
listing — or a handle rebuilt from the index — still names it. Stopping it ends the client, which
detaches it.

`kill_all` (daemon shutdown) closes the detach-watcher registry, empties the index
(`drain_terminals`), cancels every task and SIGKILLs what outlives 5 s. It waits on the async
timer, never the blocking pool: on Tddy Desktop shutdown runs on the UI thread, and must not queue
behind blocking work it does not own. A tmux-run main is only a tmux
client, so cancelling it **detaches** it and the agent's tmux session keeps running; a tab's tmux
session is the user's and is never touched. An ended terminal is classified (`tmux_reattach.rs`) when
it is the main or a client of an agent's tmux session — a tmux-wrapped agent tab; a shell, and a tab
attached to the user's own tmux session (kind `"tmux"`, which carries no tmux run), are clients of
nothing the session keeps and are not classified. Only a **main's** end drops the session's managed
workflow and exposure or announces an agent end; a tab's agent ending leaves the session's own agent
state alone, and a tab client that ends while its agent lives hands the tab to its own detach watcher.

`with_claude_launch_flags(argv, initial_prompt, append_system_prompt_file, extra_args)` (`argv.rs`)
inserts `--append-system-prompt-file` and the extra arguments before any positional prompt; the PTY
launch (`start_with_options`) and the tmux launch (`tddy-agent-launch`'s `claude_cli_tmux`) both build
`build_claude_argv` through it, so the two cannot diverge.


`tmux_session_lives(os_user, name)` answers whether a tmux session exists, or why that cannot be told
(tmux could not be run as that user); a session close reads "cannot tell" as a survivor.
`tmux_session_alive` answers the same with a refused run logged and read as `false`.
## Exit hooks

`on_exit: Option<ExitHook>` is work to finish once the process has exited. `ExitHook`
(`cli_session_manager/pty_spawn.rs`, re-exported from `cli_session_manager`) is a boxed `FnOnce`
receiving the terminal's capture (`Arc<Mutex<TerminalCapture>>`) and returning a future. `spawn_tool`
takes it at spawn, so a fast exit cannot slip past it. The terminal-cleanup task runs it once the process
has exited **and** its output is complete (the PTY runtime reports the exit only after its reader has
drained, see `tddy-pty`), and removes the terminal from the index only once the future has completed.

`CliSessionManager::exit_hook_settled(session_id)` waits for a pending hook of the session's main
terminal when its process has exited. It returns at once when no hook is pending, or when the process is
still running — "still running" meaning its PTY control is still in the PTY registry, where the runtime
registers it before the ready signal and from which it drops it the moment the process exits. A resume
calls it before reading what the previous run's hook recorded (`tddy-agent-launch`'s resume-token
recorder).

Tests: `whole/wiring-tests/tests/exit_hook.rs` — `a_resume_waits_for_the_exit_hook_of_the_run_before`,
`a_resume_does_not_wait_for_a_run_that_is_still_going`.

## Recording the main terminal

`cli_session_manager/capture_recorder.rs` records a session's `main` terminal to disk so its history
outlives the process. `record_main_capture(session_id, path)` registers the running `main` (a session
with none is logged and not registered; registering again replaces, and closes, the earlier
registration). While `main` runs its capture is rewritten to `path` every `RECORDING_INTERVAL` (30 s,
`tddy_task`; `with_recording_interval` overrides it), through `CaptureRecording::record`. The final
write is the PTY runtime's **exit hook** (`tddy_pty::PtyExitHook`, installed by `spawn_tool` for the
`main` terminal only), which runs before the terminal leaves the PTY registry — so a stopped `main`
that can no longer be found running already has a complete recording. A `closed` flag under one async
mutex keeps a periodic write from landing after the exit write.

`main_capture_recording_path(tddy_data_dir, session_id)` (`<data dir>/sessions/<id>/terminals/main.capture`,
`MAIN_CAPTURE_RECORDING`) lives here, beside the writer, so `tddy-agent-launch` can compute it without
depending on `tddy-session-lifecycle`; the readers re-export it. `tddy-agent-launch` registers the
recording on start and on resume.

Tests: `whole/wiring-tests/tests/capture_recorder.rs` (a real PTY, a 50 ms interval) —
`a_registered_main_is_recorded_with_its_last_output_before_it_leaves_the_index`,
`a_running_main_is_recorded_on_the_interval`, `an_unregistered_session_is_never_recorded`.

`tddy_session_lifecycle` re-exports both modules (`cli_session_manager`, `session_toolcall`) and keeps
`claude_cli_session` as a historical alias of `cli_session_manager`.

## What opens a terminal

The manager spawns nothing itself: it is given a `PtySpawner` (`set_pty_spawner`, which the session
host calls with its `HostAssembly`'s, or `with_pty_spawner` for a manager no host is built over). With
none installed a spawn fails with "no PTY spawner is installed in this session manager", and no
terminal is listed. The daemon installs `tddy-pty`'s `NativePtySpawner`; tests install
`tddy_pty_testing::a_pty_spawner()`. Suites that assert what the real pump does in order, and the one
for an adopted terminal (`brokered_terminal.rs`), are in `whole/wiring-tests`.

## Spawning for an OS user

`pty_runtime::{PtyRuntime, PtySpawnSpec}` spawns an interactive tool as a registered task for a
target `os_user`, which `tddy_pty` has no notion of. It resolves uid, gid and home through
`tddy-daemon-kernel-privilege` (its `plan_privilege_change_from` deciding the change), front-loads a
`setpriv` launcher when a root daemon drops to another user, refuses with `CannotBecomeUser` before
any PTY opens when a non-root daemon is asked for another user (the same refusal `ListTmuxSessions`
makes), and adds the child's `HOME`/`PATH` overrides. It then hands the resolved argv and env, with
the spec's `exit_code_in_output`, to the manager's `PtySpawner`. An unresolvable user fails the task and
reports the reason, without leaking a PTY pair. Its unit tests pin the refusal, the `setpriv`
wrapping, the untouched same-user spawn and the privilege library's helpers.

The control-lease values, terminal kinds, `TmuxSession` and `snapshot_and_subscribe` come from
`tddy_terminal_rpc_api`.

## Process tabs

`cli_session_manager/process_tab.rs` holds a PTY-less `main` tab for a tool session's `tddy-coder`:
`register_process_tab(session, kind, pid, exit, holder)`, `process_tab`, `signal_process_tab` and the
crate-private `stop_process_tab` (called by `stop_session`). A tab counts in `live_agent_sessions`, is
absent from `list_terminals`, and leaves when its `tddy_task::ExitReceiver` resolves; a generation
number keeps a late exit from removing the tab of a resumed child. `ProcessTabHolder` (`stop`, `signal`)
is implemented beside each spawn backend, in `tddy-agent-launch`. `ChildExit` and the exit channel live
in `tddy-task`, so this crate does not depend on the spawn backends.

## Agent and user process environments

`tddy_pty::PtySpawnSpec.env_base` is `PtyEnvBase::{Inherited, Cleared}`. `spawn_rendered_main` — every
agent main — spawns on `Cleared`: the child sees exactly the spec's env (the daemon-computed agent env)
plus the PTY's own `TERM=xterm-256color` and `COLORTERM=truecolor`, which stand over any the spec names.
`spawn_tool` and the user's terminals (Bash, tmux clients) stay `Inherited`: a user's terminal is not an
agent, and still sees the daemon's environment. `spawn_tool_on(env_base, exit_code_in_output, …)` is
the shared spawn both reach. `spawn_rendered_client_main` is `spawn_rendered_main` for a main whose
process is a transport's client to an agent on a target: its `tddy_pty::ExitCodeInOutput` says how the
agent's status is read from what a client that exits with a constant code (Coder's `coder ssh`, 1)
printed last, so the terminal's status — and the `main exited` line and `AgentEnd` built from it — is
the agent's own. `spawn_rendered_client_tab(session_id, terminal_id, worktree_path, ClientTab)` is its sibling
for a **tab** (`#session-liveness` 6/8): the same transport client, registered under the tab's id, never `main`
(refused for `main` and for an id already live), so nothing of the session's main — its recording, its exit hook,
its status — is touched and the client's exit ends the tab alone; it takes `spawn_tool_on`'s existing parameters.
Tests: `whole/wiring-tests/tests/agent_env_allow_list.rs` (`an_agent_main_spawned_through_spawn_rendered_main_sees_no_unlisted_daemon_variable`,
and the guard `a_user_terminal_still_inherits_the_daemon_environment`).

## Supervised cross-user spawns

`CliSessionManager` holds a `tddy_spawn_api` `UserTerminals` port (`set_user_terminals`, wired at
daemon startup with `tddy-spawn`'s `SupervisorTerminals`). When the port names a supervisor socket
and `os_user != daemon_user`, `pty_spawn.rs` opens the terminal through it and adopts the returned
master with `PtySpawner::adopt_with_exit_hook` instead of a local spawn.
A same-user or unsupervised spawn, and every spawn of a manager given no terminals, is local; the
kernel then refuses another user with `CannotBecomeUser`. Tmux `pane_env` files for
such sessions are written by `write_pane_env_file_via_shell` (`tmux/pane_env.rs`,
`tmux/session.rs`): the `0600` file goes over `OsUserShell` stdin so it lands owned by `os_user`
without `libc::chown`, and no env value appears on shell argv.
Tests: `tests/supervised_pane_env.rs`.