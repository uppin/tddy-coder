# Initial Discovery: task-log (#start-tab 1/8)

**Changeset**: [2026-12-20-start-tab-task-log.md](./2026-12-20-start-tab-task-log.md)
**Date**: 2026-12-20
**Passes**: 2

## Combined Conclusions

See the changeset's State A; node-specific facts are in Exploration 2. Exploration 1 is the
streak's whole-work discovery, copied in full.

## Exploration 1: whole-work discovery for the `#start-tab` streak — 2026-12-20

### Combined Conclusions

**Packages in play**: `tddy-agent-launch` (start task, list feed, remote launch), `tddy-task` (spec/log/kept — API sufficient as is), `tddy-service` (session.proto start entries; `StartRemoteCall.Outcome`), `tddy-remote-shell` (recorder), `tddy-tool-engine` (ledger fold of a new outcome), `tddy-daemon-rpc` tests (`InProcessPeers` two-host harness), `tddy-session-web` (drawer rows, start view, tab), `tddy-client-web` (routes, per-host clients), `tddy-session-create-web` (NewSessionModal), `tddy-workspace-web` (`TaskLogView`/`useTaskLog`, reused), `tddy-storybook`.

**State A — what exists**

1. A start is observable only by whoever holds its `StreamStartSession` response stream, or — for orchestrator/spawner MCP starts only — through the start ledger file on the orchestrator's host (`GetSessionStart`, ExecuteTool only, never forwarded, no list API).
2. The streamed start runs as a `start_session` task (`start_task.rs`), spawned with no log, no labels, empty session id and 5-minute retention (`session_coordinate_handlers.rs:324-336`). `TaskContext::log()`, `set_result`, `Retention::Kept` and `spawn_with(TaskSpec)` exist and are enough to make the task its own durable progress record.
3. The NewSessionModal starts with **unary** `StartSession` (not a task; no progress; blocks); only `CreateSessionPane` streams and folds `phase` + `cloneProgress` (ignores remote calls).
4. A session becomes listable only when `.session.yaml` is written — after the agent launched. Its id is minted after the clone and reaches the client only in the final response. The session list (`WatchSessions` per-user feed, peers paced 15–60 s) has no notion of a start.
5. The web tab strip exists only inside `SessionRuntime` (attached) or `DormantSessionRuntime` (listed, stopped); both need a `SessionEntry`. `dropEnded` is the existing auto-close pattern; `DormantSessionRuntime.agentTab` the precedent for non-terminal Agent-slot content; `TaskLogView` already renders a task's log from any host (`SessionWorkQueueTab.tsx:173-175`).
6. On a target, the legacy many-call launch spawns the agent's PTY client (`remote_agent_launch.rs:389-407`, from `shell.interactive` at 550) outside `RecordedShell`, so the tmux-creating call is never a remote call. The one-call host-script path records its one call.
7. Cross-host: `WatchTask`/`ReadTaskOutput` refuse forwarding, but the web addresses the owning host directly; `CancelTask` forwards.

**Constraints and conflicts**

- No in-flight PR or claimed code issue in the path (no wait-or-proceed fork).
- Over-budget files in the path: `session_list_feed.rs` 681 (TODO `2026-12-06-session-list-feed-over-the-file-length-budget.md`, operator: no splits), `SessionsDrawerScreen.tsx` 593, `SessionMainPane.tsx` 512, `NewSessionModal.tsx` 502, `remote_agent_launch.rs` 678 prod — new code goes in new modules, edits to these stay minimal.
- 8 tmux tests red on macOS (`2026-11-28-agent-launch-tmux-tests-red-on-macos.md`): local verification hazard; CI is the authority.
- `start_session_args_parity` is skipped by CI (`2026-12-14-…`): run it locally if `StartSessionRequest` changes.

**Open design questions** — for the interview: list-row content; tab content (task log lines vs step list); failed-start lifetime and dismissal; which starts get rows (web only vs every streamed start incl. orchestrator children); which entry points hand off (modal only vs pane/dialog too); cancel in the tab; how the interactive launch call is reported (new outcome).

### Exploration 1: docs/ft, TODO backlog, code issues, WIP, git/PRs — 2026-12-20

**Agent**: Explore subagent
**Scope**: docs/ft feature docs; docs/dev/todo; packages/*/docs/code-issues; docs/dev/1-WIP; git log + open PRs

#### Facts that change the design

1. **Web starts write no start-ledger record.** `StartLedger` writers: orchestrator `StartSession` tool (`packages/tddy-daemon-rpc/src/exec_tool/project_home/port.rs:155`, `.../daemon_home.rs:187`) and the conversation spawner (`packages/tddy-agent-launch/src/conversation_spawn_handler.rs:104,133`), both via `begin_recorded_start` (`packages/tddy-agent-launch/src/conversation_start.rs:45,76`). Record lives under the orchestrator's home session dir (`docs/ft/daemon/project-concept.md:669-673`). Web progress exists only on the `StreamStartSession` response stream.
2. **The start task carries no output.** `session_coordinate_handlers.rs:324-336`: `task_registry.spawn(StartTask{..}, "start_session", "", Vec::new())` — no `with_log`, no channels (so `WatchTask`/`ReadTaskOutput` read nothing), empty `session_id`, default retention (5 min after finish, `background-tasks.md:238`), not `Retention::Kept`. `WatchTask`/`ReadTaskOutput`/`GrepTaskOutput` are local-only (`failed_precondition` for a remote id, `background-tasks.md:269-270, 387-388, 398-399`); only `CancelTask` forwards.
3. **NewSessionModal starts with unary `client.startSession`** (`packages/tddy-session-create-web/src/useNewSessionModalStart.ts:56`) — no progress, no task id, no cancel. Only `CreateSessionPane` streams (`session-drawer.md:952`: main variant "is not streamed").
4. **Interactive PTY launch unrecorded**: `packages/tddy-agent-launch/src/remote_agent_launch.rs:397-414` — `launch_on_target` calls `session.manager.spawn_rendered_client_main(...)` with a `ClientMain` (`tmux_run` 387-395); PTY client, not an observed exec, never reaches `remote_calls`. `judge_the_start` (`:423`, def `:602`) then waits for the pid file.
5. **One-call start only with a cached script**: `launch_manifest.rs:458-490` (`TargetLaunchGate { LegacyExplicit, LegacyUntailored, OneCall{..} }`, `decide_target_launch`). With no cached script → `LegacyUntailored` → many-call path. `opencode_cli_spawn/harness_launch.rs:334-361` takes `launch_through_the_host_script` only for `OneCall`; else hook log, shim install, `launch_on_target` (`:412`). The 28-call Coder start most likely ran the legacy path.
6. **Precedent UI**: Resume toast streams steps/elapsed/in-flight remote command (`StreamResumeSession`, #1181; `session-terminal-tabs.md:212-216`); `TaskLogView`/`useTaskLog` (`packages/tddy-workspace-web/src/tasks/`) follow a task's log channel; `CreateSessionStartProgress.tsx` (89) + `startProgress.ts` (68) render the step list.

#### docs/ft — current behaviour

- `docs/ft/daemon/project-concept.md:656-693` § Asynchronous session start: `StartSession` returns `{start_id, task_id, daemon_instance_id}` at once; ledger at `<home session dir>/artifacts/session-starts/<start_id>.json` drained by a background consumer on the orchestrator host, outlives the 5-min task retention, follows forwarded starts via the relayed stream. `GetSessionStart`: `state` (running/succeeded/failed/cancelled), `step {step,status,detail?}`, `clone_progress {stage,percent}`, `session_id`, `branch`, `worktree`, `display_name`, `base_commit`, `base_behind`, `error`, `remote_calls` (≤50, `{host, command, duration_ms, outcome, exit_code, stderr_tail}`, command cut to 200 chars). Restart → running record `failed: daemon restarted during the start`. "Tool, sandboxed and stack-child starts emit no steps". `CancelSessionStart` forwards `CancelTask`.
- `project-concept.md:149-178` Cloning at session start: `STEP_CLONE` before the worktree; `CloneProgress` (stage, percent, objects, bytes, throughput) ≤4/s; no deadline; `<dest>.partial-<uuid>`; supervised host via `SpawnStreamed`.
- `docs/ft/daemon/background-tasks.md:139-177`: streamed start = `start_session` task (`packages/tddy-agent-launch/src/start_task.rs`), first event `StartTaskStarted { task_id, daemon_instance_id }`; unary `StartSession` not a task, not cancellable. 105-121 `TaskChannel`, `with_log`. 234-249 5-min TTL, `Retention::Kept` 24 h. 251-287 seven RPCs, `WatchTask` replay contract. 310-326 Web UI `TaskLogView`/`useTaskLog`. 385-399 known gap: streaming multi-host `WatchTask` deferred; `forward_to_peer` unary-only.
- `docs/ft/daemon/session-agent-roster.md:670-718` A start has a deadline: `session_start_timeout_secs` 600; `DEADLINE_EXCEEDED` names step + in-flight call; stream emits `remote_call_activity` `started` (target, command) then `stderr_line` per line under one `call_id`; `GetSessionStart.in_flight_remote_calls` (`call_id`, `host`, `command`, `last_stderr`).
- `docs/ft/daemon/remote-managed-worktree.md:96-112` agent "starts there in an interactive remote shell"; 433-494 split start: streamed forward `forward_start_session_relaying`, 5 s keep-alive, 30 s idle relay (`PEER_FORWARD_STREAM_IDLE_TIMEOUT`); 496-517 B's `started` relayed after A's, create pane cancels the last task it was told about.
- `docs/ft/coder/spawn-conversation.md:59-87`: `spawn_conversation_status`/`_cancel` read the ledger; `StartLedger::recovered_in_session_dir`; child-as-tab `childSessions = sessions.filter(s => s.orchestratorSessionId === parentSessionId)`.
- `docs/ft/web/session-drawer.md`: 36-63 drawer items, `sessionDrawerLabel()`; 204-233 New session modal ("+" in `SessionProjectGroupHeader`, route `#/sessions/project/<projectId>/new`); 296-333 six indicator states (`sessionIndicatorFor`); 335-397 Active/Remaining partition (`partitionSessionsByActivity`), row order `createdAt` desc; 399-498 list = `WatchSessions` (snapshot + per-session events) ∪ common-room participants, `SessionManager` (`sessionManager.ts`), create targets the selected host; 897-933 Start progress: "Creating session on <host>" steps *Cloning repository*, *Worktree*, *Semantic index*, *Agent* with `…`/`✓`/`✗`, "disappears when the session is created", failed keeps it, no-step starts show no list; 935-953 Cancel via `CancelTask` (needs `taskClient`); 973-991 Post-Create navigates to `/sessions/:newId` and auto-attaches; 993-1015 `CreateSessionPane` props.
- `docs/ft/web/session-terminal-tabs.md`: Agent tab id `"main"`, not closable; `+` menu; tmux tabs; child-session tabs; 124-129 "A Shell start opens its tab itself"; 199-237 stopped sessions + Resume toast (steps, elapsed, remote command); requirements 1-13 (10 = resume steps).
- `docs/ft/web/create-session-package.md`: package owns "the form, … the start progress list"; NewSessionModal 51-115, four kinds; "A started session is selected as a created session is".
- Changelogs read: daemon `2026-10-24-start-progress.md` (+ clone-progress, supervised-clone-progress, split-start-streams, start-progress-start-cancel, spawn-diag), `2026-11-18-start-visibility.md`, `2026-11-30-remote-call-visibility.md`, `2026-12-13-host-launch-one-call-start.md` ("exactly one remote call … missing or stale script fails the start and names the explicit `legacy_connect` retry … Progress still streams per phase from the one call's output", #1237), `2026-11-23-target-tmux-agent.md` (`tmux new-session -A -s tddy-<session>`), `2026-12-12-target-tmux-default.md`, `2026-12-04-new-session-modal.md`; web `2026-10-24-start-progress-step-list.md`, `-start-progress-start-cancel.md`, `2026-12-04-new-session-modal.md`, `2026-12-04-host-roster-task-output-view.md`, `2026-12-06-drawer-list-repairs-its-watch.md`, session-tabs changelogs, child-conversation-as-a-session-tab, tasks-ui WatchTaskList.
- ft 1-WIP PRDs (satellite, host-desktops, restructure-refusal) — none bear on this feature.

#### docs/dev/todo — relevant entries (all open unless stated)

| File | Why deferred | What closes it |
|---|---|---|
| `2026-10-24-peer-forwarding-tests-use-livekit-below-the-binary-boundary.md` | test-architecture change across daemon/livekit/session crates | in-memory `PeerForwarder` adapter, two daemons in one process; seeds `tddy-daemon-kernel/tests/common_room_forwarding.rs`, `tddy-session-split/tests/split_room_hosting_port.rs`; extended by `2026-11-05-tests-use-cheap-rpc-livekit-only-for-compatibility.md` (43 LiveKit test files) |
| `2026-10-24-clone-no-deadline-tests-need-a-slow-clone-seam.md` | slow clone needs fake git on PATH; no prod seam | configurable git exe in `DaemonConfig` or throttled `file://` origin |
| `2026-10-24-streamed-start-keepalive-through-a-slow-worktree-step-untested.md` | worktree cut is a free fn | worktree-cut port on `LaunchSessions`, paused-clock `StartKeepAlive` test |
| `2026-10-24-stream-create-project-and-add-to-host-clone-progress.md` | developer scoped streaming to session creation | streaming `CreateProject`/`AddProjectToHost` |
| `2026-10-24-supervised-clone-daemon-side-test-needs-a-running-supervisor.md` | no supervisor testkit | — |
| `2026-10-24-cancelled-start-waits-out-an-in-flight-worktree-cut.md` | token not threaded into tddy-git | killable worktree add |
| `2026-10-25-forwarded-start-cancel-reports-left-in-place-on-the-caller.md` | caller-side undo reads other host's dir | forward the branch read |
| `2026-10-25-cancelled-start-leaves-its-pushed-branch-on-origin.md` | developer decision | — |
| `2026-10-03-start-phases-and-code-index-warm-skip-sandboxed-tool-and-split-starts.md` | per-path changes | `begin_phase`/`end_phase` for sandboxed/tool/stack-child starts |
| `2026-08-13-docs-ft-daemon-background-tasks-md-claims-taskservice-unary-methods-pe.md` | — | TaskService unary `daemon_instance_id` silently ignored |
| `2026-08-01-session-attach-ui-follow-ups.md` | `StreamSessionActivity`/`StreamAcpReplay`/`WatchTask`/`WatchTaskList` refuse `PeerRoute::Forward`; idle deadline sized for short streams; needs keepalive frame | keepalive on open-ended streams then migrate; do not bound relay channel. **Blocks a peer-held tab built on `WatchTask`** |
| `2026-12-08-sandboxed-and-tool-resumes-report-no-stream-progress.md` | step shapes unspecified | — |
| `2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md` | product decision | — |
| `2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md` | Coder-only incident | — |
| `2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md` | connect deadline | — |
| `2026-11-16-coder-hosts-never-run-against-a-real-deployment.md` | narrowed | measured ~6–8 s per `coder ssh` call |
| `2026-11-23-split-remote-agent-launch-after-target-tmux.md` | #target-tmux stacking | split per `oversized-file-remote-agent-launch.md` |
| `2026-11-28-agent-launch-tmux-tests-red-on-macos.md` | pre-existing | 8 tmux tests red on macOS — local verification hazard |
| `2026-11-03-detached-tmux-agent-output-is-not-recorded.md` | partly answered by #1218 | — |
| `2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md` | operator declined watchdog | remove manual refresh later |
| `2026-12-06-session-list-feed-over-the-file-length-budget.md` | operator: no splits | `session_list_feed.rs` 521 lines |
| `2026-12-03-sessions-drawer-screen-crossed-500.md`, `2026-12-04-sessions-drawer-screen-over-500-lines.md` | deferred with consent | file now 593 |
| `2026-10-23-session-status-streams-do-not-reconnect.md` | reconnect design | — |
| `2026-10-26-forwarded-conversation-spawner-is-refused-the-start-tools.md` | proto change | — |
| `2026-11-22-coder-target-back-channel-and-activity-cursor.md` | live workspace | — |
| `2026-11-19-coder-remote-agent-local-paths.md` | narrowed | start_id format `start-1795066655480-49443-2` |
| `2026-12-14-ci-did-not-run-start-session-args-parity.md` | — | `start_session_args_parity` skipped by CI; run locally if `StartSessionRequest` gains a field |
| `2026-12-19-deaf-peer-relay-idle-unreported.md` | — | mid-stream idle relay not reported |
| `2026-12-19-agent-launch-oversized-files-grown-by-token-renewal.md` | no sweep planned | — |
| `2026-10-17-clone-passphrase-prompt-verification-gaps.md` | needs LiveKit/second host | — |

No TODO exists for: pending rows in the session list, a start-progress tab, recording the interactive PTY launch in `remote_calls`, task output for a start, a ledger for web starts.

#### Code issues (none claimed; repo-wide `Claimed by` only in tddy-code-restructuring/tddy-zed-extensions, all "none")

- tddy-tool-engine: `complexity-start-session-args-schema-schema-offering.md`. No record on `start_ledger.rs` (479 lines).
- tddy-agent-launch (26): incl. `complexity-remote-agent-launch-launch-on-target.md` (6 params > 5), `oversized-file-remote-agent-launch.md` (678 prod; seams: `remote_agent_launch/target_tmux.rs`, `remote_agent_launch/startup.rs`), `oversized-file-launch-manifest.md` (583), `oversized-file-opencode-cli-spawn-harness-launch.md`, `oversized-file-target-tmux-tab-tests.md` (580), `complexity-svc-start-session-core-start-session-core.md` (842, standing debt).
- tddy-task: `complexity-terminal-capture-feed.md`, `oversized-file-terminal-capture.md` (705).
- tddy-daemon-rpc: 8 records (exec_tool ports, host tools, project_home watches, work queue tools, project_coordinate_handlers).
- tddy-session-lifecycle: `complexity-daemon-rpc-handler-handle-rpc.md`, `oversized-file-test-util.md`.
- tddy-session-web: `oversized-file-sessions-drawer-screen.md` (593, Restructure: required, operator no-split), `oversized-file-session-main-pane.md` (512, defer after #hard-stop).
- tddy-session-create-web: `oversized-file-use-create-session-pane-state.md` (506). `NewSessionModal.tsx` 502 lines, no record.
- tddy-workspace-web: `oversized-file-use-model-registry-fan-out.md`.
- tddy-cli-sessions: `complexity-pty-spawn-spawn-tool-on.md`, `oversized-file-pty-spawn.md` (615).
- No code-issues dir: tddy-session-driver, tddy-terminal-web, tddy-client-web, tddy-remote-shell, tddy-ui-web, tddy-chat-web, tddy-livekit-web, tddy-react-commons.

File sizes: `CreateSessionPane.tsx` 387, `CreateSessionStartProgress.tsx` 89, `NewSessionModal.tsx` 502, `startProgress.ts` 68, `useNewSessionModalStart.ts` 81, `SessionDrawer.tsx` 449, `SessionDrawerItem.tsx` 177, `SessionTerminalTabs.tsx` 273, `SessionsDrawerScreen.tsx` 593, `sessionManager.ts` 419, `useSessionsDrawerSessionList.ts` 115, `TaskLogView.tsx` 162, `useTaskLog.ts` 309, `start_ledger.rs` 479, `remote_agent_launch.rs` 1076, `start_task.rs` 262.

#### WIP and git

- No active changeset in `docs/dev/1-WIP/` touches start ledger, session list, tabs or remote agent launch.
- `git log -- start_ledger* remote_agent_launch.rs`: 36 commits; key: #1255 key unlock in start, #1181 resume progress, #1082 remote-call visibility, #948 failing target start names command, #753 StartSession handle + GetSessionStart/CancelSessionStart. Recent: #1266 (host launch script start), #1267, #host-launch #1235–#1239 (#1237 one remote call), #1207 passphrase in modal, #1184 reactivate was-live, #session-tabs #804–#810, #844 create-session package, #start-parity #751–#758, #831 start deadlines.
- Open PRs: none touching these paths except stale #155 (`connection.proto`, 2026-04). No in-flight conflict, no claimed issue → no wait-or-proceed fork.

### Exploration 2: web session list, start flows, session tabs, cross-host, tests — 2026-12-20

**Agent**: Explore subagent
**Scope**: tddy-session-web, tddy-session-create-web, tddy-client-web, tddy-workspace-web, tddy-storybook, session.proto, tasks.proto, cypress support

#### Session list (`tddy-session-web`)

- `SessionsDrawerScreen.tsx` (593; mounted by `tddy-web/src/app/App.tsx:234-237`): list from `useSessionsDrawerSessionList(...)` (191–208) → `sortedSessions`, `drawerSessions`, `addOptimisticSession`, `manualRefresh`, `listLoadError`; renders `<SessionDrawer sessions={listedSessions} … onNewOrchestrator={openNewSessionModal}/>` (442–484) and `<SessionsDrawerDetailPane … onSessionCreated={handleNewSessionStarted} sessionPane={<SessionMainPane …/>}/>` (518–581); `handleNewSessionStarted(sessionId, notice)` (402–407) → `handleSessionCreated`; `clientForHost = (id) => connectHost(id)?.clientFor(SessionService)` (106–111).
- `useSessionsDrawerSessionList.ts`: `useSessionManager(client, sessionToken, participants, selectedInstanceId)` (49–60); `drawerSessions` (82–102) drops jailed codebase halves.
- `useSessionManager.ts`: watcher `client.watchSessions({sessionToken, includePeers:true},{signal})` (51–57); fetcher `listSessions` (62–74); `useSyncExternalStore`.
- `sessionManager.ts` (419): `REFRESH_INTERVAL_MS = 2000` only without a watcher; `applyWatchEvent` snapshot/upsert/removed/unreachable (196–228); reconnect with backoff; `addOptimisticSession(entry)` (312–317) keyed by `sessionId`; `recompute()` (401–418) merges selected-host rows, optimistic rows, participant rows, sorts by creation.
- `utils/crossHostSessions.ts`: `owningHostForSession(session, fallback) = session.daemonInstanceId.trim() || fallback` (79–81); `mergeActiveAndFetchedSessions` (97–128) synthesizes rows for live participants.
- `SessionDrawer.tsx` (449): `groupSessionsByProject` → `withProjectHomeGroups` → `withEveryProjectGroup` → `pinProjectsWithActiveSessions` (170–178); `<SessionProjectGroup>` with `ProjectHomeEntry` + `<SessionGroupBody sessions={rows}/>` (306–351); collapsed strip `CollapsedSessionDot` (233–242).
- `SessionDrawerGroups.tsx`: `SessionGroupBody` (168–197) `partitionSessionsByActivity`, "More" fold; `DrawerRow` (60–76) wraps `SessionDrawerItem`.
- `SessionDrawerItem.tsx` (177): row model `SessionEntry`; test ids `sessions-drawer-item-${sessionId}`, `sessions-drawer-item-label-…`; `SessionIndicatorDot` or house icon; no starting/progress affordance.
- `utils/sessionProjectGroups.ts`: `ProjectSessionGroup { projectId; label; sessions: SessionEntry[] }`.
- `lib/sessionIndicator.ts`: `"disconnected"|"connected"|"working"|"needs-input"|"unreachable"|"was-live"` — no "starting".
- `useSessionsDrawerScreenActions.ts`: `handleChildSessionStarted` (74–90) → `addOptimisticSession(create(SessionEntrySchema,{sessionId, …}))` — only pending-row mechanism, needs a session id. `handleSessionCreated(sessionId)` (107–126): closes list, `awaitingCreatedSessionIdRef.current = sessionId`, navigates `sessionsDrawerPathForSession`, `connectSession(sessionId, sessionToken, connectHost(selectedInstanceId))`, `requestSessionsRefresh()` — attaches through `selectedInstanceId`, not the start's host.
- `useSessionsDrawerActivation.ts:113-126`: unknown id → `setUnknownSession(true)` unless `awaitingCreatedSessionIdRef.current === selectedSessionId`.

#### Start flows (`tddy-session-create-web`)

- `NewSessionModal.tsx` (502): clients on the selected daemon (76–82); `useNewSessionModalStart(client, terminalClient, onStarted)` (251); `submit()` (305–365) stages attachments then `start(buildCodingRequest|buildOrchestratorComposerRequest|buildMainCheckoutRequest|buildShellRequest)` with `daemonInstanceId: resolvedDaemon` (derived host → parent + `target`); button "Starting…" (495); `StartPassphrasePrompt instanceId={resolvedDaemon} active={starting}` (486). Modal blocks until unary returns; no progress.
- `useNewSessionModalStart.ts:56`: `const res = await client.startSession(request);` → `onStarted(res.sessionId)`; Shell → `terminalClient.startTerminalSession(tabFor(res.sessionId))`.
- `CreateSessionPane.tsx` (387): `<CreateSessionStartProgress hostLabel={startingHostLabel} progress={startProgress}/>` (338); passphrase prompt (343–347); `CreateSessionActions … startCancel` (349–357).
- `useCreateSessionSubmit.ts`: `startSessionStreamed(sent, (task) => {startTask.current = task; …})` (151–154); `onCreated(res.sessionId)` (165); `cancelStart` → `taskClient.cancelTask({sessionToken, taskId, daemonInstanceId})` (189–203).
- `hooks/useSessionAttachments.ts:390-430`: `for await (const event of client.streamStartSession(request))` — `attachmentProgress`, `result`, `started` → `onStarted(task)`, else `setStartProgress(current => startProgressAfter(current, event))`; throw → `startProgressFailed`; success → `NO_START_PROGRESS`. LiveKit transport ignores `AbortSignal` on server streams.
- `startProgress.ts` (68, not exported from index): `StartProgressStep { step: StartPhase_Step; state: "active"|"done"|"failed"; detail? }`, `StartProgressState { steps; clone: CloneProgress|null }`, `startProgressAfter` handles `phase` + `cloneProgress` only; `remoteCall`, `remoteCallActivity`, `worktreeReady`, `keepAlive` ignored.
- `CreateSessionStartProgress.tsx` (89, exported): `STEP_ROWS` CLONE "Cloning repository", KEY_UNLOCK "Unlocking SSH key", WORKTREE, SEMANTIC_INDEX, AGENT; test ids `create-session-start-progress`, `-heading`, `create-session-start-step-${name}` (`data-state`), `create-session-start-step-detail`, `create-session-clone-progress`.
- `CreateSessionDialog.tsx`: PR-Stack overlay hosting the streamed pane (`tddy-workqueue-web/src/WorkQueueView.tsx:389`).
- `SessionsDrawerDetailPane.tsx`: `/sessions/project/:id/new` → `{sessionPane}<NewSessionModal projectId daemonInstanceId={selectedInstanceId} onStarted={onSessionCreated}/>`.

#### Resume progress precedent

- `tddy-session-web/src/resumeProgress.ts` + `ResumeProgressList.tsx`: `resumeProgressAfter` folds `phase` + `remoteCall` into `{steps:[{step, state:"running"|"done", startedAtMs}], lastRemoteCall}`; spinner/check/elapsed per step + last remote call; test ids `resume-progress`, `resume-progress-step`.

#### Proto (`packages/tddy-service/proto/session.proto`)

- `SessionService` (25–92): `ListSessions`, unary `StartSession`, `StreamStartSession` (stream `StartSessionEvent`), `StreamResumeSession`, `StreamEnsureProjectHomeSession`, `WatchSessions`. **No RPC lists or reads starts.**
- `StartSessionEvent` oneof (739–754): `attachment_progress`, `result`, `phase`, `keep_alive`, `clone_progress`, `started` (`StartTaskStarted{task_id, daemon_instance_id}`), `remote_call` (`StartRemoteCall{host, command, duration_ms, outcome, exit_code, stderr_tail, call_id}`), `worktree_ready` (`{branch, worktree, base_commit, base_behind}`), `remote_call_activity` (`{call_id, started{host, command} | stderr_line}`).
- `StartPhase.Step` (141–158): WORKTREE=1, SEMANTIC_INDEX=2, AGENT=3, CLONE=4, REATTACH=5, SESSION_FILES=6, KEY_UNLOCK=7.
- `CloneProgress` (820–836): stage, percent, objects_*, bytes_received, bytes_per_second, line.
- `SessionEntry` (461–604): 46 fields incl. `daemon_instance_id`, `project_id`, `liveness`, `target`; no start/task field.

#### Tasks

- `tasks.proto`: `ListTasks`, `GetTask`, `WatchTask` (FAILED_PRECONDITION for remote `daemon_instance_id`), `CancelTask` (forwardable), `WatchTaskList` (local only), `ReadTaskOutput`, `GrepTaskOutput`. `TaskInfo`: kind, status, session_id, labels (incl. `host`), `log_next_offset`, channels; `CHANNEL_KIND_LOG`.
- `tddy-workspace-web/src/tasks/useTaskLog.ts` (309): `useTaskLog({taskId, daemonInstanceId})` → `useDaemonClientFor(TaskService, daemonInstanceId)`; requests with `daemonInstanceId: ""` so the addressed peer answers locally; tail via `ReadTaskOutput`, follow via `WatchTask{channelId:"log", fromOffset}`.
- `TaskLogView.tsx` (162): `TaskLogLines` + `TaskLogView`; test ids `task-log-view`, `task-log-line-<offset>`, `task-log-end-state`, `task-log-error`. Used by `tddy-session-web/src/SessionWorkQueueTab.tsx:15,173-175`; session-web already depends on workspace-web.
- `tddy-agent-launch/src/start_task.rs`: no `ctx.log()` (only `terminate_task.rs:471` appends) — start task log empty.

#### Session view and tabs

- `SessionMainPane.tsx` (512): `isCreating` → `CreateSessionPane` (292–306); else selected session → `SessionWithActivitySidebar` → `baseView` (252–285) = `SessionAgentConversationLayer` + runtime layer (one `SessionRuntime` per attached runtime) + `overlay` (workflow view or `DormantSessionRuntime`, 200–238); `sessionBaseViewMode` (`sessionBaseView.ts`) `"workflow"|"activities"|"terminal"`. Every branch needs a `SessionEntry`.
- `SessionRuntime.tsx`: `useSessionTerminals(...)` (116–129); `<SessionTerminalTabs …/>` (268–288); pane stack `sessions-terminal-pane-main`, terminal panes, child panes, `TerminalControlLayer`, `SessionConnectionOverlay` (301–433).
- `SessionTerminalTabs.tsx` (273, presentational): fixed `sessions-terminal-tab-agent` "Agent", no close (145–153); terminal tabs `sessions-terminal-tab-${id}` + close; child tabs `sessions-child-tab-${sessionId}`; agent-conversation tabs `sessions-agent-tab-${id}`; `NewTerminalMenu`; fullscreen toggle. Non-terminal tabs exist (child/agent conversations); no generic tab slot.
- `useSessionTerminals.ts`: `AGENT_TERMINAL_ID = "main"` (14); `SessionTerminal { terminalId; kind; tmuxSession?; inTmux? }` (26–34); `{terminals, activeTerminalId, setActive, open, close, dropEnded, error}`; `dropEnded` removes a tab without RPC and falls back to Agent — existing auto-close pattern; `useActiveTabMemory()`.
- `DormantSessionRuntime.tsx`: tab strip for a stopped session, Agent pane body injected via `agentTab: React.ReactNode` (precedent for non-terminal Agent-slot content).
- Routing `tddy-client-web/src/appRoutes.ts`: `/sessions`, `sessionsDrawerPathForSession(id)`, reserved `/sessions/new`, `/sessions/project/:id/new`, `/sessions/project/:id/settings`, `/sessions/project-home/:id[/replace]`; `isSessionsDrawerPath` accepts any `/sessions/<segment>`; `useSessionsDrawerInspector.ts:22-23`.

#### Cross-host

- `tddy-client-web/src/ports/clients.tsx`: `useHostConnector()` (106–132), `useHostConnection`, `useHostClient`, `useDaemonClientFor(service, instanceId)` (187), `useDaemonClient` (192).
- `useSessionsDrawerOwningHost.ts`: clients on `owningHostForSession(selectedSession, selectedInstanceId)` incl. `TaskService`.
- Reading a peer start: address the peer directly (`useTaskLog` pattern); `WatchTask`/`WatchTaskList` refuse forwarding.

#### Tests and stories

- `tddy-session-web/cypress/support/rpc/inMemory.tsx` `mountWithRpc`; `drawerWorld.tsx` routed per-host world; `perDaemonLiveKitRpc.tsx`, `perHostClients.tsx`; `withSelectedDaemon.tsx`; `daemonSessionHostBackend.ts` `aSessionServiceBackend(scenario)` (no `streamStartSession`, `watchSessions`, TaskService); `support/component.ts:90-116` `registerUnaryBackedStream` (streamStartSession from startSession stub → one `result`; watchSessions from listSessions `holdOpen, relistMs:300`; spec implementation wins, e.g. `SessionsDrawerManualRefresh.cy.tsx:81-102`).
- `tddy-connectrpc-testkit/src/backend.ts`: `anInMemoryRpcBackend().implement(...).onUnary(...).failWith(...)`, `callsTo(method)`, `UnaryBackedStream`.
- Page objects `support/pages/sessionsDrawerPage.ts`, `sessionTerminalTabsPage.ts`, `dormantAgentTabPage.ts`, `createSessionPage.ts`; `support/testIds.ts`.
- Example specs: `SessionsDrawerCrossHostAcceptance.cy.tsx` (`mountWithPerDaemonLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen/>, …))`), `SessionsDrawerProjectComposerAcceptance`, `SessionTerminalTabsAcceptance.cy.tsx`, `DormantSessionTabsAcceptance`, create-web `CreateSessionStartProgress.cy.tsx` (`aGate()` holds a stub stream mid-flight), `CreateSessionStartCancel.cy.tsx`, `NewSessionModalAcceptance.cy.tsx`, `NewSessionModalPassphrasePrompt.cy.tsx`.
- Stories only in `packages/tddy-storybook/src/<pkg>/…` (`storyPlacement.test.ts`): `SessionDrawer.stories.tsx`, `NewSessionModal.stories.tsx`, `CreateSessionPane.stories.tsx`, `TaskLogLines.stories.tsx`.
- Commands: `bun test src`, `bun run typecheck`, `./dev bun run cypress:component -- --spec cypress/component/<Spec>.cy.tsx` from the package dir. `packages/tddy-session-web/src/packageBoundary.test.ts` forbids tddy-web/livekit imports and asserts exported surface.
- TODO: `docs/dev/todo/2026-12-10-new-session-modal-over-500-lines.md`.

### Exploration 3: backend start path, start task, remote-call recording, listing, cross-host — 2026-12-20

**Agent**: Explore subagent (+ parent Grep/Read of `tddy-task` API and `watch-sessions.md`)
**Scope**: tddy-tool-engine start ledger, tddy-agent-launch start path, tddy-task, tddy-remote-shell, tddy-daemon-kernel peer calls, session.proto/tasks.proto, session listing

#### Start ledger (`packages/tddy-tool-engine/src/start_ledger.rs`, 479)

- Header 1–16: start runs as `StreamStartSession`; `begin_recorded_start` reads to the first event, then drains the rest into a `StartLedgerRecord` in the background; "a file under the orchestrator's own session directory".
- 38–39 `GET_SESSION_START`, `CANCEL_SESSION_START`. 45–52 `StartHandle{start_id, task_id, daemon_instance_id}`. 57–62 `StartState{Running,Succeeded,Failed,Cancelled}`. 67–75 `StartStep{step: String, status, detail}`. 79–82 `StartCloneProgress{stage, percent}` (latest only). 86–124 `StartLedgerRecord` (current step only; no ordered history of steps or lines). 175–185 dir `artifacts/session-starts`. 191–208 `recovered_in_session_dir` marks running → failed. 211 `read(start_id)`; **no list API**. 300–346 `begin_recorded_start_with` (first event must be `Started`; `start_id = "start-{ms}-{pid}-{seq}"` at 471). 362–394 `record_until_end`.
- `start_ledger/progress_fold.rs` (114): `apply_progress` folds Phase, CloneProgress, RemoteCall (removes in-flight by `call_id`, cap `MAX_REMOTE_CALLS`), RemoteCallActivity (Started → `InFlightRemoteCall`, StderrLine → `last_stderr`), WorktreeReady; ignores KeepAlive/AttachmentProgress/Started.
- `start_ledger/remote_calls.rs` (68): `MAX_REMOTE_CALLS = 50`; `RemoteCallOutcome { Exited, TimedOut, Unreachable }`; `RemoteCallRecord`, `InFlightRemoteCall`; scrubbed with `tddy_remote_shell::scrub_credentials`, `command_head`.
- Readers: `project_home_tools.rs:320-339` `get_session_start` → `ProjectHomePort::get_session_start` (`tddy-daemon-rpc/src/exec_tool/project_home/port.rs:159-165`, a local file read, never forwarded); `conversation_start_status`. Only via `ExecToolService/ExecuteTool`. No ConnectRPC.
- `conversation_start.rs:45-79` `begin_recorded_start` uses `stream_start_session_at_session_coordinate` (forwards to the peer when named); 84–128 `cancel_recorded_start` (local or `peer_calls::forward_cancel_task`).
- `tddy-daemon-rpc/tests/async_start_acceptance.rs`: ExecuteTool StartSession/GetSessionStart/CancelSessionStart; a `post-checkout` hook holds the worktree step; support `support::{a_host, InProcessPeers, HOST_A, HOST_B}` — **an in-process two-host harness already exists** (`a_start_on_another_host_is_followed_from_the_orchestrator_until_it_succeeds` :317, `cancelling_a_start_on_another_host_stops_it_there` :343, `a_start_whose_fetch_fails_reports_the_failing_call_and_names_its_step` :572, `no_credential_reaches_the_remote_call_log` :612).

#### The start task

- `packages/tddy-agent-launch/src/session_coordinate_handlers.rs:273-335` `stream_start_session_at_session_coordinate`: `PeerRoute::Forward` → `peer_calls::forward_stream_start_session(slot, &peer, &req)` (relays events); else `self.task_registry.spawn(StartTask{service, req, tx, daemon_instance_id}, START_TASK_KIND, "", Vec::new())` — no session id, no channels, no log, no labels, default retention.
- `start_task.rs` (262): `START_TASK_KIND = "start_session"`; `TaskBody::run` sends `Started{task_id, daemon_instance_id}` first, then `run_start` (wraps `start_session_core_cancellable(req, &sink, cancel)` in `with_activity_keepalive`), then `Result`/`Err`; all sends `let _ = tx.send(...)` — a departed client does not stop the start; no `ctx.log()` writes (forwarding task at 223–229 is the seam).
- `tddy-task`: `TaskSpec{kind, session_id, labels, retention, channels, with_log}` (`task.rs:39-49`), `spawn_with(body, spec)` (`registry.rs:105-164`), `spawn(body, kind, session_id, channels)` no log (245–256); `TaskContext::log()` → `TaskLog::append(stream, text) -> u64` (`task_log.rs:220`); `TaskContext::set_result(json)` (`task.rs:316`) → `TaskInfo.result_json`; labels immutable after spawn (`TaskLabels`, `TaskHandle::labels`); `Retention::Kept` 24 h persisted to `<root>/<task_id>/task.json` + `log.jsonl`, `restore_kept()`; `registry.subscribe_list()`, `list_and_subscribe`, `list_matching(TaskFilter)`.
- `tddy-daemon-sandbox/src/task_service.rs`: `watch_task` 112–235 rejects any non-empty `daemon_instance_id`; `read_task_output`/`grep_task_output` 267–330 same, "task has no line log"; `cancel_task` 239–265 the only forwarded call; `ListTasks` not user-scoped (TODO :73).
- `tasks.proto` `TaskInfo` (73–95): task_id, kind, status, exit_code, error_message, created_unix_ms, channels, `result_json`, `session_id`, `labels`, `finished_unix_ms`, `log_next_offset`, `kept`. `TaskLogLine{offset, unix_ms, stream(STDOUT|STDERR|INFO), text}`.

#### The unrecorded interactive launch

- `remote_agent_launch.rs` `launch_on_target` 363–426: `clear_the_agent_pid_file`, `plan_the_launch`, `write_rendered_session_files`, `pre_trust_a_claude_clone` go through `shell.exec` (recorded); `client_argv_and_env` (485) → `transport_client_from` (538) → `shell.interactive(command)` at **550**; 389–407 `session.manager.spawn_rendered_client_main(session_id, ClientMain{argv, env, tmux_run, …})` — local PTY running `coder ssh …`/`ssh -t …` with `remote_agent_tmux_command` (181–199: `cd <wt> && exec $SHELL -lc '…tmux new-session… ; exec tmux -T clipboard attach-session -t =tddy-<id>'`); then `judge_the_start` (602–650) polls via `shell.exec` (recorded).
- `tddy-remote-shell/src/recorded.rs`: `RemoteCallSink{started, output, report}`; `RecordedShell::run` wraps `exec`/`exec_observed` (128–138, 152–200); `exec_streamed` (140–142) and `interactive` (144–146) are unrecorded passthroughs; `next_call_id` private.
- `cli_session_worktree.rs:370-468` `recorded_by(shell, progress)` → `RecordedShell::new(shell, ProgressCalls(weak tx))`; `ProgressCalls` maps started/output → `progress.remote_call_activity`, report → `progress.remote_call(StartRemoteCall{…, call_id})`. Callers `opencode_cli_spawn.rs:197`, `cli_session_worktree.rs:289,377`, `resume.rs:106`.
- One-call path: `opencode_cli_spawn/harness_launch.rs:157-300` `launch_through_the_host_script` → `launch_manifest::launch_target_session` (`launch_manifest.rs:380`) via `shell.exec` (recorded); spawns no PTY. Gate `opencode_cli_spawn.rs:319-345`.

#### Ordering and listing

- `opencode_cli_spawn.rs` 113–124 session dir created early; 163–190 worktree; 296 `begin_phase(Agent)`; 469 `end_phase(Agent)`; **505–512 `write_session_metadata` only after the agent launched**. `claude_cli_spawn_steps.rs:166-186` early `.session.yaml` only for role sessions.
- `cli_branch_starts.rs:85` `session_id = Uuid::now_v7()` in `cli_start_prelude`, after the clone; `svc_start_session_core.rs:277` `provision_project_for_start` (STEP_CLONE) before any session id; 321–337 workspace id caller-chosen or minted; 365–400 worktree/semantic-index phases. `requested_session_id = 33` honoured only for `workspace`.
- `tddy-session-activity/src/session_reader.rs:93-150`: listed only when `<sessions>/<id>/.session.yaml` exists.
- `session_id` reaches the client only in the final `StartSessionResponse`.
- `packages/tddy-service/docs/watch-sessions.md`: one `SessionListFeed` per OS user (`tddy_agent_launch::session_list_feed`, 681 lines; `session_list_feed_ports.rs` 315; `session_list_feed_task.rs` 270); re-lists on notification, dir change (250 ms debounce), 30 s fallback; **peers listed by the feed at a 15 s pacing doubling to 60 s on unchanged answers**, back to 15 s on a change. `SessionListEvent{snapshot|upsert(SessionEntry)|removed(SessionRemoved{session_id, daemon_instance_id})|unreachable}` (proto 280–305); `ListSessionsResponse{sessions, unreachable_hosts}` (308–312).

#### Cross-host

- `tddy-daemon-kernel/src/peer_calls.rs` 62–75 `forward_stream_start_session`; 108–137 `forward_start_session_relaying`; 148–161 `forward_cancel_task`. `peer_forwarding.rs` 106/119 `PEER_FORWARD_TIMEOUT = 30 s`, `PEER_FORWARD_STREAM_IDLE_TIMEOUT = 30 s`. `start_deadline.rs` 600 s default.
- The web reaches any daemon with per-host clients (`useHostClient`, `useDaemonClientFor`); a task-log tab works for a peer-held start given `{task_id, daemon_instance_id}` (from `started`), a log, and retention past 5 min.

## Exploration 2: task-log follow-up — 2026-12-20

- The forwarding loop in `start_task.rs::run_start` (:214-220) is the one place every progress event passes; logging there (before `tx.send`) keeps line order equal to stream order.
- `resolve_os_user` (`session_coordinate_handlers.rs:285`) is already computed at the spawn and discarded — the `os_user` label costs nothing.
- A branch conflict is a **result** (`StartSessionResponse.branch_conflict`, field 5) with an empty `session_id`, not an error: the end line must call it `failed` and the task must end failed, or n3 would list it as succeeded forever.
- `decode_log_line` must accept lines without `tag` (logs written before this change, and every non-start task).
