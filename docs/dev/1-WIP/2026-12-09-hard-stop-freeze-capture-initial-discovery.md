# Initial discovery — #hard-stop freeze-capture

Companion of [2026-12-09-hard-stop-freeze-capture.md](./2026-12-09-hard-stop-freeze-capture.md). Exploration 1–2 are the streak's whole-work discovery, copied in full; later sections are this node's own.

## Combined conclusions

- No capture exists anywhere. `tddy-metrics::process_tree` gives the tree (pid, ppid, comm, footprint, CPU), but no thread state or stacks.
- The capture point is inside n1's termination task, between grace expiry and SIGKILL.
- The post-mortem review's M1 tool list: `ps -o pid,stat,wchan,rss,etime`, `footprint`, `vmmap --summary`, `sample <pid> 3`. On Linux, `/proc/<pid>/{status,stat,wchan,stack}` and the per-thread equivalents.
- A capture directory goes under `<session>/artifacts/`. Today nothing surfaces arbitrary artifacts on the web, so that part is a todo.
- macOS-only tests do not run on CI (todo 2026-12-06).

## Exploration 1 — the stop path, signal delivery, liveness and capture (Explore agent, 2026-12-09)

**Brief:** map every session-stop entry point down to the signal, who holds the pid, existing
escalation helpers, liveness signals usable for "frozen", any existing diagnostic capture, where a
capture file could live, the tests that pin stop behaviour, and remote targets.

### 1. Entry points

- **Web UI Terminate:** `packages/tddy-session-web/src/useSessionsDrawerPaneActions.ts:176` →
  `signalSession(sessionId, Signal.SIGTERM, …)`.
- **`SignalSession` RPC:** `tddy-session-lifecycle/src/service.rs:96` →
  `svc_session_lifecycle_ports.rs:169` → `tddy-agent-launch/src/svc_signal_delete_session.rs:29` →
  `terminate_session_dir` (`:75-96`).
  - SIGTERM/SIGKILL (`ends_the_agent`, `:417-423`) with a `tmux_session` in `.session.yaml` →
    `end_tmux_run` (`:101-115`).
  - Otherwise `signal_session_dir` → `signal_held_session` (`svc_signal_session.rs:27-44`): a process
    tab → `signal_process_tab` (`:48-70`); else `deliver_signal(pid)` (`:85-122`):
    ```rust
    let alive = unsafe { libc::kill(pid as i32, 0) } == 0;
    ...
    let ret = unsafe { libc::kill(pid as i32, os_signal) };
    ```
    Returns at once: no wait, no escalation.
- **`TerminateSession` tool:** `tddy-tool-engine/src/project_home_terminate.rs:35-57` →
  `tddy-daemon-rpc/src/exec_tool/project_home/port.rs:283-290` → `terminate_session_dir(…, Sigterm)`.
- **Project delete/update:** `tddy-daemon-rpc/src/project/project_sessions.rs:50-71` — SIGTERM via
  `signal_session_dir` (not `terminate_session_dir`; a tmux-run home session only signals the client).
- **CloseSession:** `close_tabs.rs:44-72` `end_main` = `terminate_session_dir(SIGTERM)`; then
  `close_task.rs:327-334` `stop_what_holds_the_worktree` (`close_tabs.rs:124-142`):
  `cli_manager.stop_session_unheld` (task cancel), `sandbox.stop()`, tab jails, workspace jail; then
  polls `survivors_of` up to `ENDED_WITHIN = 10s` (`:21`, `:217-235`). A survivor fails the step;
  nothing kills it.
- **Tabs:** `svc_terminal_ports/recorded_tabs.rs:305-355` — tab jail stop, `tmux kill-session`
  (SIGHUP only), `stop_terminal` (task cancel).
- **DeleteSession:** `svc_signal_delete_session.rs:148-207` — `end_everything_running` (`:211-234`):
  `kill_recorded_tmux_session` (`:491-539`) → `tmux_agent_end::end_tmux_run_agent`
  (`AGENT_END_GRACE` = 5 s), then tabs; `forget_session_state` (`:320-353`): `cli_manager.stop_session`,
  `sandbox.stop()`, `tab_jails.stop_session`, `jail.stop()`. The `.session.yaml` pid is deliberately
  not signalled.
- **Daemon shutdown:** `tddy-daemon/src/runtime/tasks.rs:30` → `svc_shut_down_children.rs:26-50` —
  `cli_manager.kill_all()` (`terminals.rs:270-311`) cancels every task then `reap_or_kill`
  (`:327-351`, 50 ms poll, `KILL_ALL_GRACE` = 5 s, SIGKILL survivors); tmux-run agents deliberately
  left running; sandbox `stop_all`, tab jails, workspace jails.

### 2. How the agent runs and who gets the signal

- **Interactive cursor-cli / claude-cli / codex-cli** (`launch: agent_cli`) run in a daemon PTY
  (`tddy-pty`). Cancel branch `tddy-pty/src/runtime.rs:221-226`:
  ```rust
  _ = cancel.cancelled() => {
      let _ = signal_pid(setup.pid as i32, libc::SIGTERM);
      let _ = signal_pid(setup.pid as i32, libc::SIGKILL);
  ```
  Back-to-back, pid only. The pid is the PTY child (agent, or a `setpriv` exec front,
  `tddy-daemon-kernel/src/privilege_drop.rs:43-48`, same pid). `portable_pty` makes it session and
  group leader, so `killpg` would reach descendants; nothing sends one. `SignalSession` reaches the
  same pid via `PtyHandle.pid` (`svc_signal_session.rs:9-21`).
- **`run_in_tmux`** (`cli_harness_tmux.rs:1-11`, `claude_cli_tmux.rs:1-7`): agent is the pane process;
  `.session.yaml` `pid` = pane pid; start time in `tabs.yaml` (`tmux_main_roster`).
  `tmux_agent_end.rs:63-79`: kill tmux session, then
  ```rust
  if !signal_if_still(pid, start, libc::SIGTERM) { return; }
  ... poll process_start(pid) every 100ms until grace ...
  if signal_if_still(pid, start, libc::SIGKILL) { log::warn!(...outlived its grace period; killed it) }
  ```
  Start-time identity check (`process_start`, `tddy-cli-sessions/src/process_start.rs`, `sysinfo`).
  Pid only.
- **Sandboxed** (`tddy-daemon-sandbox/src/sandbox_session.rs`): `runner_pid()` (`:97-104`) is what
  `SignalSession` SIGTERMs; `stop()` (`:143-170`) → `JailProcess::kill_and_reap`
  (`jail_exit_watch.rs:70-77`) = immediate SIGKILL + wait. Group fallback
  `terminate_sandbox_process` (`:398-412`): `kill(-pid, SIGTERM)`, 200 ms, SIGKILL pid and group.
- **Tool sessions** (`tool_process_tab.rs`): owned child `stop()` = SIGTERM, SIGKILL after
  `STOP_GRACE` = 5 s (`:139-159`) via `tddy_spawn::child_signal::ToolSignal` (`child_signal.rs:52-63`);
  supervised child via `stop_session`/`signal_session` RPCs; `SignalSession` → `signal()` single signal
  (`:161-169`).
- **Supervisor** (`tddy-supervisor/src/supervisor/session_table.rs:319-355`): group TERM, sleep
  `shutdown_grace_secs` (default 20, `config.rs:54`), group KILL if same generation. `signal_session`
  (`:370-386`) pid only.
- **Headless turns** (`tddy-agent-backend/src/backend/turn_process.rs:140-152`): `killpg(pgid,
  SIGKILL)` on `TurnGroup` drop / Ctrl+C / turn deadline (`headless_driver.rs:280-362`, 4 h).
- **Who knows the pid:** `session_process_roots.rs:72-140` — pane pid (start-verified,
  `tmux_pane_root` `:41-67`), else main `PtyHandle.pid`, else process-tab pid, else sandbox
  `runner_pid`, plus bash terminals' pids.

### 3. Existing escalation implementations (no shared helper; ~8)

| Location | Behaviour | Grace |
|---|---|---|
| `tmux_agent_end.rs:63-96` | start-time-guarded async poll | 5 s |
| `tool_process_tab.rs:139-159` | owned tool child | 5 s |
| `tddy-task/src/registry_monitor.rs:20-58` | `cancel_task` safety net: 5 s body, SIGTERM, 2 s, SIGKILL to `pid_slot` | 5+2 s |
| `terminals.rs:327-351` | `reap_or_kill` at shutdown | 5 s |
| `supervisor/session_table.rs:319-355` | process group, generation-guarded | configurable |
| `tddy-session-activity/src/session_deletion.rs:215-231` | blocking, zombie-aware; workspace runner pid file only | 5+3 s |
| `tddy-tool-engine/src/contained_shell.rs:159-173` | group TERM then KILL | 200 ms |
| `tddy-lsp/src/server_body.rs:27-29,306-309` | graceful then `start_kill` | 500 ms |

Also `tddy-desktop/src-tauri/src/bounded_shutdown.rs:16-20`.

### 4. Liveness signals usable for "frozen"

- `.session.yaml` `activity_status` + `updated_at`, bumped per `ReportSessionStatus`
  (`tddy-changeset/src/session_metadata.rs:395-414`); statuses from Claude/Cursor hooks.
- Active/idle phase: `tddy-session-activity/src/idle_transitions.rs` (`Running`/`ExecutingTool`).
- Transcript inference: `tddy-session-agents/src/session_agent_inference.rs`
  (`AgentActivity.at_unix_ms`, `session_agent_status.rs:101-107`), in memory.
- PTY output: `tddy-task/src/terminal_capture.rs:49-69` monotonic `end_offset`, no timestamp;
  `terminals/main.capture` rewritten every `RECORDING_INTERVAL` (`capture_recorder.rs:1-28`).
- CPU: `tddy-metrics-store/src/session_processes.rs` (#1168, merged) walks each session tree per tick:
  `session_cpu_seconds_total`, footprint, process count, top 5.
- `tddy-task/src/idle.rs` `IdleTimeoutTracker` (relay, LSP only).
- tmux `#{pane_dead}` (`tddy-cli-sessions/src/tmux/pane.rs:59-69`). No pane-activity read.
- **No agent-level watchdog exists.**

### 5. Diagnostic capture

None (`sample`, `spindump`, `/proc/<pid>/stack`, gdb, lldb, eu-stack — no hits). Building blocks:
`tddy-metrics/src/process_tree.rs` (`read_process`, `ProcessTree::walk`; libproc / `/proc`),
`sysinfo` (status R/S/D/Z/T), `/proc/<pid>/stat` read in `session_deletion.rs:74-91`.

### 6. Session dir and surfacing

`<tddy_data_dir>/sessions/<id>/`: `.session.yaml`, `tabs.yaml`, `terminals/main.capture`, `logs/`,
`artifacts/` (e.g. `artifacts/session-starts/`, `start_ledger.rs:178`), `sandbox/`.
`ListSessionWorkflowFiles`/`ReadSessionWorkflowFile` allowlist only (`session_workflow_files.rs`);
context docs surface manifest artifacts under `artifacts/` (`session_context_docs.rs:1-25`).

### 7. Tests pinning stop behaviour

- `tddy-daemon-rpc/tests/terminate_session_acceptance.rs:103-198` — SIGTERM received; stub
  `held_agents.rs:10-60` (`trap 'echo TERM > record; exit 0' TERM`).
- `signal_session_unit_tests.rs:157` — SIGKILL reaches a live process.
- `tddy-session-lifecycle/tests/delete_session.rs:150` (tmux agent `trap '' HUP`), `:175` (reused pid
  never signalled), `:102` probably vacuous.
- `close_session.rs:729,762,1217,1861` — `AgentTemperament::IgnoresHangupAndTerminationAndNeverReadsItsPane`
  (`trap '' HUP TERM`, `tmux_agent_support/mod.rs:95-116`) — closest existing frozen-agent model.
- `tool_session_liveness_acceptance.rs:368-430`, `tddy-task/tests/cancellation.rs:188`,
  `supervisor_session_lifetime.rs:246-316`, `kill_all_tests.rs`, `tddy-lsp/tests/server_body_test.rs:67`,
  `tool_process_tab.rs:231-245`.

### 8. Remote targets

- tmux-run: `remote_agent_launch/target_tmux_tab.rs:227-245` only `tmux kill-session` (SIGHUP);
  close checks `target_tmux_session_lives` (`:272-295`).
- Non-tmux: held pid is the local `coder ssh`/`ssh` client. Metrics skip target sessions
  (`session_process_roots.rs:93-95`).

### Todo records read

- `docs/dev/todo/2026-08-03-tddy-supervisor-deliberate-gaps-and-follow-ups.md` — `SignalSession`
  direct `kill` EPERMs under the supervisor (TERM/KILL map to `stop_session`); supervisor shutdown
  signals pid not group; PTY sessions not brokered.
- `docs/dev/todo/2026-09-15-the-daemon-orphans-its-sandbox-children-on-shutdown.md` — shutdown
  orphaning resolved; open: restart policy, jail death found per call, 100 ms tab-jail poll.
- `docs/dev/todo/2026-11-22-coder-target-stop-reads-exit-code-1.md` — Stop SIGTERMs local
  `coder ssh` (exit 1, logged as failure); fix needs main-exit classification to know the daemon sent
  the signal — a SIGKILL escalation needs the same.

## Exploration 2 — the 2026-12-06 post-mortem (parent, 2026-12-09)

Read commit `12e364bea` (branch `docs/frozen-cursor-postmortems-2026-12-06`, open PR #1167, docs only):
`docs/dev/todo/2026-12-06-frozen-cursor-session-sigterm-ignored.md` and its peer review
`…-postmortem-review.md`. Facts that bind this plan:

- Three SIGTERMs over 2 m 47 s via `SignalSession` had no effect; operator SIGKILL ended it instantly.
- A healthy cursor-agent exits on SIGTERM in ~2 s even under pressure (pids 57351, 75820).
- Frozen event loop had stopped 14 min before the first SIGTERM (mDNS cadence stopped 10:32:43; last
  hook `running` record with no `completed`; Cursor terminal file `running_for_ms` frozen).
- Review's P0s: R1 escalate TerminateSession and the UI Terminate, and signal the **process group**;
  R5 **stall watchdog** — status `ExecutingTool` with no hook event for N minutes, or a `running` hook
  record whose `completed` never arrives; M1 **forensics before the kill**: `ps -o pid,stat,wchan,rss,etime`,
  `footprint <pid>`, `vmmap --summary <pid>`, `sample <pid> 3` into the session dir.
- R2 footprint series: delivered by #1168 (merged) — `session_processes`.
- Repeated same-call-id Reads are Cursor `AwaitShell` internal polls: a repeat-count watchdog would
  fire constantly. Do not use one.
