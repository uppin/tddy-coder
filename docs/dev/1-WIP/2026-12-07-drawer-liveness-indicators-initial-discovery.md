# Initial discovery — 2026-12-07-drawer-liveness-indicators

Companion of [2026-12-07-drawer-liveness-indicators.md](./2026-12-07-drawer-liveness-indicators.md). Exploration 1 is the full whole-work discovery dump of the `#live-truth` streak, copied verbatim; node-specific passes follow.

## Combined Conclusions

See Exploration 1's Combined Conclusions; this node's slice is named in its changeset's State A.

## Exploration 1 — whole-work discovery (copied)

**Date:** 2026-12-07 · **Streak:** `#live-truth` · **Temporary:** copied into each node's
`{slug}-initial-discovery.md` as Exploration 1, then deleted at the pass-1 checkpoint.

### Combined Conclusions

1. **Liveness is in-memory only.** `is_active` is `live.contains(session_id)` (`packages/tddy-session-activity/src/session_reader.rs:104`). The live set is `cli_manager.live_agent_sessions() ∪ sandbox_manager.live_sessions() ∪ tab_jails.live_agent_sessions()` (`packages/tddy-agent-launch/src/svc_signal_session.rs:136-142`). The CLI part includes every detach-watcher hold (`packages/tddy-cli-sessions/src/cli_session_manager/terminals.rs:165`, `watched_sessions()` at `tmux_reattach.rs:64-72`: `held` ∪ `settling`).
2. **An unreachable target counts as live.** The startup re-attach (`packages/tddy-session-lifecycle/src/connection_service/svc_reattach_live_tmux_tabs.rs:60`) hands a target it cannot reach to `watch_unreachable` (`svc_reattach_live_tmux_tabs/target_chains.rs:120-146`, `:140`), and from there to `CliSessionManager::watch_detached` (`tmux_reattach.rs:472`). That holds the session live until the 900 s grace (`DETACH_UNREACHABLE_GRACE`, `tmux_reattach.rs:24`) is spent. At runtime, a client exit whose probe errors goes through `classify_ended_main` (`tmux_reattach.rs:392-414`), is logged "so its session is kept", and becomes `ClientOnly`; `hold_detached_agent` (`pty_spawn.rs:343`) then holds it. This is documented, shipped behaviour (`docs/ft/daemon/session-liveness.md` § The rule, § A daemon restart; `#target-reconnect` 1/3 and 3/3).
3. **Nothing durable records that an agent ended.** `.session.yaml` `status` is always `"active"`. It is written at create (`packages/tddy-changeset/src/session_metadata.rs:329`) and at resume (`packages/tddy-agent-launch/src/opencode_cli_spawn/resume.rs:508`), and never changed otherwise. `AgentEnd` (`packages/tddy-cli-sessions/src/cli_session_manager/agent_end.rs`) is a broadcast only. Its consumers are `tddy_session_lifecycle::session_notifications::forward_agent_ends` (bus) and the exec-tool host.
4. **Nothing records what was live at shutdown.** `kill_all` (`terminals.rs:251-289`) closes the tmux watchers, drains and cancels every terminal, and SIGKILLs survivors after 5 s. A cancelled PTY main exits as `AgentEnded` with outcome "stopped by the daemon" and **announces an `AgentEnd`** (`pty_spawn.rs:310-353`). So an end recorded from `AgentEnd` would wrongly clear sessions that were live at shutdown, unless the shutdown is told apart.
5. **The close never edits `.session.yaml`.** Its record is the `worktree-removed` marker (`packages/tddy-worktree-service/src/worktree_removed_marker.rs`). It is a file beside the yaml because `SessionMetadata` is `#[serde(deny_unknown_fields)]` (`session_metadata.rs:11`), and the same constraint applies to any new per-session fact. When the target is unreachable, the close fails at TERMINATE (`svc_close_session/close_tabs.rs:44-72`). `stop_what_holds_the_worktree` (`close_tabs.rs:122-139`) then cancels the local client, and the cancelled client is held by a watcher again (point 2).
6. **The re-attach never checks the close marker or a recorded end.** This applies both at startup (`session_ids_under`, `svc_reattach_live_tmux_tabs.rs:98-132`) and on the lazy path (`reattach_when_recorded`, `packages/tddy-agent-launch/src/claude_cli_tmux.rs:79-143`).
7. **The drawer shows one bit.**
   - `sessionIndicatorFor` (`packages/tddy-session-web/src/lib/sessionIndicator.ts:64-79`) maps `!isActive` to `"disconnected"` (grey), and everything else to green or yellow (`SessionIndicatorDot.tsx:30-35`).
   - Grouping: `utils/sessionStackGroups.ts:54-61` splits sessions into Active and Remaining by `connectionStatusForSession`.
   - Orchestrators: `useSessionsDrawerSessionList.ts:85-92` paints an orchestrator active while any session it owns is active.
8. **Resume has no progress.**
   - `ResumeSession` is unary (`packages/tddy-service/proto/session.proto:38`). The daemon resume (`packages/tddy-agent-launch/src/svc_resume_session.rs:34-230`, `opencode_cli_spawn/resume.rs:35-160`) takes no progress sink.
   - The Resume toast (`packages/tddy-session-web/src/DormantAgentTerminal.tsx:117-134,186-191`; `Toast` in `packages/tddy-ui-web/src/toast.tsx:14-51`) shows only a busy spinner and an error.
   - Pieces to reuse: `AttachmentProgressSink` (`packages/tddy-session-files/src/attachment_progress.rs:58-190`; `streaming`, `begin_phase`/`end_phase`, `keep_alive`, `remote_call`, `remote_call_activity`), the `StartSessionEvent` messages (`session.proto:631-672`, `StartPhase` `:128-147`), and on the web `startProgress.ts` plus `CreateSessionStartProgress.tsx` (`packages/tddy-session-create-web`).
9. **The project main home entry resumes first and selects afterwards.**
   - `ProjectHomeEntry.tsx:32-44` → `useEnsureProjectHome.ts:40-71` → `EnsureProjectHomeSession` (`packages/tddy-agent-launch/src/svc_ensure_project_home.rs:149-166`, `resume_stopped_home` `:297-316`, under `ENSURE_LOCK` `:57`) → `onEnsured` → select.
   - The pending state is never drawn.
10. **Selecting a session.**
    - `sessionBaseView.ts:17-39` treats `!isActive` as dormant (`DormantSessionRuntime` and `DormantAgentTerminal`, `SessionMainPane.tsx:125-128,196-226`).
    - `useSessionsDrawerActivation.ts:92-182` connects only `if (session.isActive)`. A dormant selection never auto-resumes.
    - The pane's resume is `useSessionsDrawerPaneActions.ts:105-140` (unary, `markSessionResumed`) and `resumeRetryCycle.ts`.

### Exploration 1 — runtime evidence (logs, records, processes), 2026-12-07 20:02–20:20 EET

Sources: `~/.tddy/logs/daemon` (from 19:19:47) and `~/.tddy/logs/daemon.2026-12-07T19-19-47` (from 2026-12-06 14:22 until the restart; the day boundary is at line 197090), plus `~/.tddy/sessions/<id>/`.

- **Six qape-hq sessions showed green after the restart.** All are `target.kind: coder`, workspace `remote-big`: `01a25130`, `01a2512b`, `01a25120`, `01a24f03`, `01a24efe`, `01a24ef9`. Their recorded `pid` values (the local `coder ssh` clients) are all gone.
- **The orchestrator `01a21183` is local and really runs.** It is pid 76457, started 19:22:25 with `--resume 1b6667db…`; its dot is yellow because it waits for input.
- **The startup re-attach left every Coder main "as it was", because the vault was locked.** 58 sessions got the same line, for example:
  `19:19:51.372 … svc_reattach_live_tmux_tabs] left terminal main of session 01a25130-… as it was: its target could not be reached: the vault holding this session's Coder account is locked: unlock it and try again`
- **All 58 were released together, about 41 minutes later**, with lines such as:
  `20:00:47.801 … detached session 01a25130-… has been unreachable past the grace …; releasing its hold without ending its agent`
- **`01a24ef9`'s agent was confirmed ended before the restart.**
  - `09:03:23.553 main exited: session=01a24ef9… pid=86164 outcome=exit code 0`
  - `09:05:18.058 the agent of detached session 01a24ef9-… ended (tmux session "tddy-01a24ef9-…" is gone): cleaning up`
  - It was nonetheless held live after the restart.
- **The other five lost their clients when the network dropped** (between 18:35 and 18:53, and 10:15 for `01a24f03`). `01a2512b` and `01a25120` were released past the grace at 19:17 and 19:18, before the restart. `01a24efe` was `stopped by the daemon` at the restart (19:19:37).
- **The Coder host does not resolve from this Mac:** `coder list` gives `dial tcp: lookup coder.ireland-devex.wixprod.net: no such host`. The daemon logged the same 198 times after the restart.
- **`.session.yaml` liveness fields:** all 471 records say `status: active`. None of the six carries `worktree-removed`, and no close marker was written on 2026-12-07; the newest are from 2026-12-06.
- **`CloseSession` on 2026-12-07:** one, at 18:27:45, with no marker written. `PreviewCloseSession` at 10:15:42, 18:26:39 and 18:50:18.
- **Shutdown at 19:19:37.** `kill_all: cancelling 14 task(s), 14 pid(s)` was followed by `main exited … outcome=stopped by the daemon` for the live mains, including `01a20f10`, `01a21183`, `01a24c3b` and others.

### Exploration 2 — close, status and liveness code map (Explore agent)

Findings as returned (file:line in this checkout at `d0212e6e0`):

- **Drawer close.**
  - The × is `SessionDrawerCloseControl.tsx:39-51`. It calls `useSessionCloses.requestClose` (`:189-214`), which runs `PreviewCloseSession` (`:134`) and then `runClose`, the streaming `CloseSession` (`:150`, events `step`, `needsConfirmation`, `outcome`).
  - Proto: `session.proto:67`, `:71`.
- **Indicator.**
  - `lib/sessionIndicator.ts:64-79` (`!isActive` → disconnected), `SessionIndicatorDot.tsx:30-35` (the colours) and `utils/connectionStatusForSession.ts:20-25` (which also gates the ×).
  - The client forces active in three places: `useSessionsDrawerSessionList.ts:85-92` (orchestrator), `resumedSessions.ts:45-47` and `utils/crossHostSessions.ts:112`.
- **Close task.**
  - Flow: `svc_close_session.rs:72-106`, then `close_task.rs:132-187`, which runs terminate, check, remove, record.
  - A surviving tab skips REMOVE and RECORD (`:149-155`, `:505-536`). RECORD writes the marker (`:539-557`).
  - `end_main` (`close_tabs.rs:44-72`): `FailedPrecondition` is read as "already ended" only for a non-tmux main (`:59-61`).
  - `terminate_session_dir` (`packages/tddy-agent-launch/src/svc_signal_delete_session.rs:75-96`) → `end_target_tmux_run` (`:285-304`), which returns `Status::unavailable` when the target cannot be reached.
  - `check_that_no_tab_survived` (`close_task.rs:327-350`) → `stop_what_holds_the_worktree` (`close_tabs.rs:122-139`: `cli_manager.stop_session` plus `remote_hook_followers.stop_and_remove_log`). Polls: `main_survives` (`:158-183`) and `target_main_tmux_survives` (`:186-211`).
- **Stop does not stop watchers.** `stop_session` (`terminals.rs:199-218`) cancels tasks and does not stop the watchers. The watcher loop (`tmux_reattach.rs:148-226`) re-holds on `Ok(true)` (`:170-181`), cleans up on `Ok(false)` (`:182-193`), and releases past the grace (`:210-222`).
- **Listing.**
  - The reader: `session_reader.rs:68-131`.
  - ListSessions: `session_coordinate_handlers.rs:50-65` → `session_list_feed_ports.rs:295-314` → `read_and_enrich_own_sessions` (`session_coordinate_handlers.rs:346-376`), which copies `is_active` and `status` (`:398-404`).
  - The WatchSessions feed: `OwnSessionLister::list_own` (`session_list_feed_ports.rs:41-60`).
- **Re-attach skip reasons.**
  - `ReattachSkip` Display: `reattach_outcome.rs:42-61`; log line `:103`.
  - Target main: `target_chains.rs:150-200`.
  - `claude_cli_tmux.rs:58-75,149-188` (`Ok(false)` → `TmuxSessionGone` `:165`, `Err` → `TargetUnreachable` `:166`).
  - Local probe: `require_live_tmux_session` (`claude_cli_tmux.rs:191-204`).
- **Writers of `status`.**
  - `session_metadata.rs:329`, `resume.rs:508`, `packages/tddy-session-split/src/service_util.rs:93` and `svc_resume_sandboxed_cli_harness_session.rs:144`.
  - Hook reports touch only `activity_status`, `pending_elicitation` and `updated_at` (`packages/tddy-session-activity/src/service/hook_reports.rs:162-240`; `session_metadata.rs:400-443`).

### Exploration 3 — home session, resume flow, shutdown, proto (Explore agent)

Findings as returned:

- **Home entry.**
  - Rendering: `SessionDrawer.tsx:305-339` with `projectHomeSlot` (`utils/projectHomeGroups.ts:56-70`), and `ProjectHomeEntry.tsx:62-71` (a house-shaped dot, `SessionIndicatorDot.tsx:97-117`).
  - Click: `:32-44`. `pending` is never rendered.
  - `useEnsureProjectHome.ts:40-71` awaits `ensureProjectHomeSession` and only then selects. It does not call `markSessionResumed`.
- **Pane resume.**
  - `useSessionsDrawerPaneActions.ts:105-140` (`attachClaimRef`, `resuming`, `onResumed` = `markSessionResumed`), with `handleResume` at `:151` wrapping it in `useResumeRetryCycle`.
  - `resumeRetryCycle.ts` holds `{error, nextAttemptInSeconds, running}` with a 1–30 s backoff, cancelled on a change of selection (`:108-110`).
  - `useSessionAttachment.ts:143-154` makes the unary `resumeSession` call and sets `resumeNotice`.
  - The toast's `onResume` is `resume` (`SessionMainPane.tsx:211`, `SessionsDrawerScreen.tsx:528`), which bypasses the retry cycle. The top-bar `ResumeButton` uses `handleResume` and `resumeInFlight` (`SessionMainPane.tsx:335-343`).
  - Other surfaces: `ResumeRetryNotice` (`SessionsDrawerScreen.tsx:474-480`) and `StartPassphrasePrompt` while resuming (`:491-497`).
- **Proto.**
  - Resume request and response: `session.proto:297-311`.
  - `SessionEntry`: `:386-523`. The last field is `holds_worktree = 45`. There is no `dormant`, `reachability` or `was_active` field.
- **Shutdown.** `packages/tddy-daemon/src/runtime/tasks.rs:25-38` → `svc_shut_down_children.rs:26` → `kill_all`. `main_exit.rs:76` gives "stopped by the daemon" for `TaskStatus::Cancelled`. Nothing is persisted.
- **Startup re-attach.**
  - It runs once from `tasks.rs:339-345` and walks every session directory.
  - `pre_roster_main` (`:212-248`) covers records without a roster.
  - A non-tmux main is skipped (`NotTmuxRun`, `claude_cli_tmux.rs:94`).
- **Selection.** `sessionBaseView.ts:17-39` and `useSessionsDrawerActivation.ts:92-182`, with the liveness effect at `:201-239`.
- **Related todos.** `2026-11-22-coder-target-resume-shows-no-progress.md`, `2026-11-24-session-stop-time-not-recorded.md`, `2026-10-23-project-home-running-heuristic.md` and `2026-09-27-desktop-mints-a-new-daemon-identity-per-restart-and-orphans-its-sessions.md` (the daemon id changes per restart, which matters for routing a click-resume).

### Exploration 4 — parent Grep/Read for the plan (2026-12-07)

- **`worktree_removed_marker.rs`.**
  - API: `record_*_on(fs, dir)`, `*_recorded_on`, `clear_*_on`.
  - The file holds an RFC 3339 time.
  - Its rationale names `deny_unknown_fields` as the reason it is a file.
- **Crate dependencies.** `tddy-cli-sessions` depends on `tddy-fs` and `tddy-core` only, with no `tddy-changeset` or `tddy-worktree-service`. `tddy-session-lifecycle`, `tddy-session-activity` and `tddy-agent-launch` depend on `tddy-core`, `tddy-fs` and `tddy-worktree-service` (`tddy-changeset` is test-only in lifecycle and agent-launch, normal in activity).
- **`AgentEnd` consumers.** `packages/tddy-daemon/src/runtime/mount_host.rs:58-75` (`forward_agent_ends` with `sessions_base_resolver`) and `packages/tddy-daemon-rpc/src/exec_tool.rs:221`.
- **The session's main exit handler** (`pty_spawn.rs:310-353`) runs settling → `classify_ended_main` → `hold_detached_agent` (ClientOnly) → deregister → settled → `main_ended`, which announces `AgentEnd` for `AgentEnded`.
- **`kill_all`** (`terminals.rs:251`) closes the tmux watchers *before* cancelling, so a tmux-run main cancelled at shutdown is not held. A PTY main still announces its end.
- **Code issues in the path.**
  - `packages/tddy-cli-sessions/docs/code-issues/oversized-file-tmux-reattach.md` (534 lines).
  - `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md` (541).
  - `complexity-svc-resume-session-resume-session-at-session-coordinate.md` (CRAP 462).
  - `packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md` (572).
  - None of them is claimed.
- **Work queue.** This session owns none (`work_queue_list` → PERMISSION_DENIED for a queue-addressed session), so pass-1 step 4d is skipped.
