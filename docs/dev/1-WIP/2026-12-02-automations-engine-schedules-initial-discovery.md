# Initial Discovery: automations-engine-schedules (`#automations`)

**Changeset**: [2026-12-02-automations-engine-schedules.md](./2026-12-02-automations-engine-schedules.md)
**Date**: 2026-12-02
**Passes**: 1


## Combined Conclusions

### The mechanism being retired — project-home auto-stop (`#project-home` 6/7, PR #701)

- **Policy + action**: `packages/tddy-agent-launch/src/project_home_idle.rs`.
  `IdleObservation { busy, idle_since, holds_live_watch }` is built from `.session.yaml`
  (`activity_status == "Running"` ⇒ busy; idle since `updated_at`). `should_stop` is pure: never busy,
  never with a live watch, never when the limit is 0, else `now - idle_since >= idle_stop`.
  `LaunchSessions::reap_idle_project_home_sessions(now)` lists every mapped OS user's sessions
  directory, keeps active sessions with role `project-home` only (orchestrators are never stopped), asks
  the watch store whether the session holds a live watch (`#activity-wake` 3/3), and stops through
  `CliSessionManager::stop_session` (SIGTERM then SIGKILL), then waits up to 5 s for the session to leave
  the live set.
- **Config**: `tddy-daemon-kernel/src/config/sections.rs` `ProjectHomeConfig { idle_stop_secs }`
  (default 600, `0` disables); `DaemonConfig.project_home: Option<ProjectHomeConfig>`.
- **Entry point**: `tddy-session-lifecycle/src/connection_service/handler_state.rs:296`
  `DaemonSessionHost::reap_idle_project_home_sessions` delegates to `LaunchSessions`.
- **Timer**: `tddy-daemon/src/runtime/tasks.rs` `spawn_project_home_reaper` ticks every
  `PROJECT_HOME_REAP_PERIOD` (30 s); the host is handed to it in `runtime/mount_host.rs:382`
  (`self.tasks.project_home_reaper = Some(...)`), `build_context.rs:92` initialises it to `None`.
- **Tests**: unit tests in `project_home_idle.rs`; acceptance
  `tddy-session-lifecycle/tests/project_home_idle_stop_acceptance.rs` (incl.
  `idle_stop_secs_zero_disables_auto_stop`) and `project_home_idle_watch_acceptance.rs`.
- **Feature doc**: `docs/ft/daemon/project-home-auto-stop.md`; also `project-concept.md` § Orchestrator
  sessions ("auto-stop alone matches `project-home`") and § Watching sessions (live watch holds off the
  stop).

### Two idle definitions exist today

- Reaper: busy ⇔ `Running`.
- Idle wake (`tddy-daemon-rpc/src/exec_tool/watch_wake.rs:121` `orchestrator_is_idle`): idle ⇔ main
  terminal live ∧ no own question ∧ status ∈ {none, `Done`, `WaitingForInput`, `Started`, `Ended`};
  `Running` and `ExecutingTool` are mid-turn.
- `SessionActivityStatus` (`tddy-changeset/src/session_activity.rs`): `Started`, `Running`,
  `ExecutingTool`, `WaitingForInput`, `Done`, `Ended`.

### Where a status change enters the daemon — the natural place to emit transitions

`tddy-session-activity/src/service/hook_reports.rs:161` `report_session_status_impl`: validates the
status, reads `.session.yaml` (`meta`, which carries the **previous** `activity_status`), calls
`tddy_core::update_activity_status`, records the pending question, then publishes **one** notification
through `publish_for_session` onto the `SessionNotificationBus`. Remote sessions' hooks reach the same
handler through `ActivityHookDelivery` (`tddy-session-lifecycle/.../hook_delivery.rs`). So the previous
and the new status are both in hand at one point — transitions are detectable without polling.

### Notification bus, project log, watch kinds

- `tddy-daemon-kernel/src/session_notification.rs`: `SessionNotificationKind { Activity,
  AttentionRequired }`; `SessionNotificationSource { ActivityStatus, AgentToolCall, Presenter, Agent,
  PendingQuestion, SessionEnded, Message, TrunkCommit, WorkQueue, GithubPr }`;
  `is_a_sessions_own()` marks sources the operator surfaces (drawer, Telegram, desktop,
  `ReadProjectNotifications`) skip.
- `tddy-session-activity/src/project_notification_log.rs`: per-project durable log
  (`<data dir>/projects/<id>/notifications.jsonl`), monotonic `seq`, window, cursor.
- `tddy-session-activity/src/session_watches/matcher.rs`: `WatchKind` (11 kinds, `ALL`, `as_str`,
  `parse`, `of(record)`); `WatchKind::of` maps `ActivityStatus` records to `TurnFinished` (`Done`) /
  `WaitingForInput`, others to `None`.
- `tddy-tool-engine/src/project_home_watch_tools.rs`: `WATCH_KINDS: [&str; 11]` mirrors `WatchKind`
  (a test in session-activity holds them equal).
- Watches persisted per project at `<data dir>/projects/<id>/session-watches.json` (whole-file atomic
  rewrite) — the precedent for a per-project `automations.json`.

### Orchestrator tool plumbing (the pattern new automation tools follow)

- Tool defs + JSON port in `tddy-tool-engine` (`project_home_watch_tools.rs`: names, `ToolDef`s,
  `is_project_home_watch_tool`, `execute_project_home_watch_tool` over a `ProjectHomePort`-derived
  trait). "That crate sits above this one, so the port speaks in JSON values and plain arguments."
- Dispatch in `tddy-daemon-rpc/src/exec_tool/project_home.rs:402` — an `if is_…_tool` chain in
  `DaemonProjectHome::execute`; daemon-side impl in `exec_tool/project_home_watches.rs`.
- Read-only classification `tddy-tool-engine/src/read_only.rs`; admission in
  `tddy-tools/src/exec_tool_admission.rs` (both touched by #1091).
- Role guard: only orchestrator-role callers (`is_orchestrator_role`: `project-home`, `orchestrator`).

### Actions the engine will call (already exist as ports)

- `ProjectHomeTurnPort::send_session_message(target, text)` — refuses a stopped session (naming
  `ResumeSession`), an agent with no `turn_input`, and a session waiting on a question/permission;
  pastes + submit key (`tddy-daemon-rpc/src/exec_tool/project_home/turn.rs:29`).
- `ProjectHomeTurnPort::resume_session(target, message)` (`turn.rs:51`) — `ResumeOutcome::Running` for a
  running one.
- `PostSessionMessage` — `tddy-tool-engine/src/session_message_tools.rs`, daemon side
  `tddy-daemon-rpc/src/exec_tool/session_messages.rs:111 post_message`.
- Stop — `TerminateSession` (`tddy-tool-engine/src/project_home_terminate.rs`) / the reaper's
  `CliSessionManager::stop_session`.

### Web precedent for a read-only daemon list (n4)

#1091 (pending waits): `ListPendingWaits` in `packages/tddy-service/proto/project.proto` (ProjectService),
handler `tddy-projects/src/{handler,service,lib}.rs`, daemon port `tddy-daemon-rpc/src/project/{ports,
pending_waits}.rs`, generated TS in `tddy-client-web/src/gen/project_pb.ts` +
`tddy-rust-typescript-tests/gen/project_pb.ts`, `tddy-service/tests/unbundle_service_split.rs` (closed-world
residual-method tripwire — any new RPC must be registered), web hook `tddy-session-web/src/usePendingWaits.ts`,
view `tddy-workqueue-web/src/PendingWaitsIndicator.tsx`, mounted in
`tddy-session-web/src/SessionWorkQueueTab.tsx`, Cypress `WorkQueuePanePendingWaits.cy.tsx` +
`PendingWaitsIndicatorAcceptance.cy.tsx`.

### Dependencies

No cron-expression crate in `Cargo.lock` (`cron`, `croner`, `saffron`, `chrono-tz` all absent). A cron
trigger needs a **new external dependency** — CLAUDE.md: ask first. `chrono` is already used.

### Related but distinct

`tddy-tool-engine/src/work_queue_schedule_tools.rs` (`work_item_schedule`, …) arms a merge/propagation on
work items under live conditions — work-queue scheduling, not time/event automations. Unrelated.

### Deferred-work scan (Step 2b)

- `docs/dev/todo/2026-10-23-project-home-auto-stop-untracked-processes.md` — about the reaper; the reaper
  is removed by n1 ⇒ ✅ resolved by n1. A later stop action (n3) has the same "only held sessions" reach as
  `TerminateSession`; n3 records it as a known limitation, not by reopening the entry.
- `docs/dev/todo/2026-10-23-project-home-running-heuristic.md` — replace-main stop; unrelated.
- `docs/dev/todo/2026-11-16-session-watches-are-not-shown-on-the-web.md` — same shape as n4 (a web list of
  daemon state); unrelated to automations, n4 follows its precedent.
- Code issues in path: `tddy-daemon-rpc/docs/code-issues/complexity-exec-tool-ports-list-exec-tools.md`
  (⚠ during — new tools are listed there), `tddy-daemon/docs/code-issues/complexity-mount-host-build-session-host.md`
  (⚠ during — n1 removes a wiring line, n2 adds one). None claimed (`Claimed by` absent).
- `tddy-session-lifecycle/docs/code-issues/` — check per node.

### Open questions (answered in the interview, 2026-12-02)

See each node's `## Decisions & Trade-offs`.

## Exploration 1: locating the idle-termination mechanism and its neighbours — 2026-12-02

**Agent**: parent Grep/Read
**Scope**: project-home auto-stop; notification bus; watch kinds; tool plumbing; action ports; web precedent

### Sequence

1. Grep `idle[_ -]?(terminat|timeout|shutdown|reap|kill|stop|expir)` in `packages/**/*.rs` — find the idle
   mechanism. Hits: `tddy-task/src/idle.rs` (generic tracker, LSP/relay), `tddy-agent-launch/src/project_home_idle.rs` (the one).
2. Read `packages/tddy-agent-launch/src/project_home_idle.rs` — whole module.
3. Grep `project_home_idle|ProjectHomeConfig|idle_stop_secs|reap_idle_project_home|IdleObservation` — every
   reference (config, host entry, daemon task, tests, docs, code-issue mentions).
4. Read `packages/tddy-daemon/src/runtime/tasks.rs:300-350` — the reaper task.
5. Read `docs/ft/daemon/project-home-auto-stop.md` — feature doc.
6. Grep `watch|wait|schedul|cron|timer|wake` in `docs/ft/daemon/project-concept.md`; Read § Project-home
   session, § Orchestrator sessions, § Watching sessions (lines 197–245, 1042–1175).
7. Grep `automation` across packages/docs — no automations engine exists.
8. Grep todo backlog for `project.home|idle|auto-stop|reaper|schedul|cron|watch`; read the three relevant entries.
9. List code-issues of agent-launch, daemon, tool-engine, daemon-rpc, session-activity, daemon-kernel;
   grep `Claimed by` — none claimed.
10. Read `tddy-tool-engine/src/project_home_watch_tools.rs:1-80` — tool pattern.
11. Read `tddy-session-activity/src/session_watches/matcher.rs:11-180` — `WatchKind`, `of`, `watch_matches`.
12. Read `tddy-session-activity/src/project_notification_log.rs:1-60`.
13. Read `tddy-daemon-kernel/src/session_notification.rs:8-90` — kinds and sources.
14. Grep `fn report_session_status`; Read `tddy-session-activity/src/service/hook_reports.rs:161-241`.
15. Read `tddy-daemon-rpc/src/exec_tool/watch_wake.rs:110-140` — `orchestrator_is_idle`.
16. Grep `enum SessionActivityStatus` — `tddy-changeset/src/session_activity.rs:18`.
17. Grep `Cargo.lock` for cron crates — none.
18. `git show --stat` of #1091 (pending waits) and #930 (watches) — file sets for the web and tool precedents.
19. Read `tddy-daemon-rpc/src/exec_tool/project_home.rs:395-430` — tool dispatch chain.
20. Read `tddy-tool-engine/src/project_home_turn_tools.rs:140-186` and
    `tddy-daemon-rpc/src/exec_tool/project_home/turn.rs:20-90` — turn / resume ports.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|------|----------------|------------|--------------|
| Grep | `idle…(stop|reap|…)` | `packages/**/*.rs` | `project_home_idle.rs:6,59-76`, `tddy-task/src/idle.rs:8`, `tddy-lsp/src/registry.rs:214` |
| Grep | `idle_stop_secs` | packages | `config/sections.rs:201-214`, `project_home_idle_stop_acceptance.rs:68-70,302`, `project_home_idle_watch_acceptance.rs:40` |
| Grep | `project_home_reaper` | `tddy-daemon/src` | `tasks.rs:56,272,331`, `mount_host.rs:382`, `build_context.rs:92` |
| Grep | `automation` | packages, docs | only prose (desktop, Telegram, coder docs) — no engine |
| Grep | `wake_when_idle` | packages | `watch_wake.rs`, `project_home_watches.rs`, `session_watches.rs`, matcher, store, delivery |
| Grep | `ListPendingWaits` | packages | `project.proto`, `tddy-projects`, `daemon-rpc/src/project/*`, `usePendingWaits.ts`, Cypress spec |
| Grep | `^name = "(cron|croner|saffron|chrono-tz)"` | `Cargo.lock` | none |

### Inspected files

#### `packages/tddy-agent-launch/src/project_home_idle.rs`
**Why**: the mechanism to retire.
**Excerpt**:
```rust
pub fn should_stop(obs: &IdleObservation, now: SystemTime, idle_stop: Duration) -> bool {
    if obs.busy || obs.holds_live_watch || idle_stop.is_zero() {
        return false;
    }
    now.duration_since(obs.idle_since)
        .is_ok_and(|idle| idle >= idle_stop)
}

impl LaunchSessions {
    pub async fn reap_idle_project_home_sessions(&self, now: SystemTime) -> Vec<String> {
        let idle_stop = Duration::from_secs(self.config.project_home.as_ref().map_or_else(
            || ProjectHomeConfig::default().idle_stop_secs,
            |c| c.idle_stop_secs,
        ));
        ...
            for session in sessions {
                if !session.is_active || session.session_role != PROJECT_HOME_ROLE {
                    continue;
                }
        ...
        self.cli_manager.stop_session(session_id).await;
        if self.leaves_the_live_set_within(session_id, EXIT_WAIT).await {
```

#### `packages/tddy-daemon/src/runtime/tasks.rs`
**Why**: the timer that drives it.
```rust
const PROJECT_HOME_REAP_PERIOD: Duration = Duration::from_secs(30);
...
fn spawn_project_home_reaper(
    host: Arc<tddy_session_lifecycle::connection_service::DaemonSessionHost>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(PROJECT_HOME_REAP_PERIOD);
        ticker.tick().await; // consume the immediate first tick
        loop {
            ticker.tick().await;
            let stopped = host
                .reap_idle_project_home_sessions(std::time::SystemTime::now())
                .await;
```

#### `docs/ft/daemon/project-home-auto-stop.md`
**Why**: the shipped contract.
```markdown
A running **project-home** session ... is stopped automatically once its agent has been idle for
`project_home.idle_stop_secs`. ... No other session is ever auto-stopped.
project_home:
  idle_stop_secs: 600   # default (10 minutes); 0 disables auto-stop
```

#### `packages/tddy-session-activity/src/service/hook_reports.rs`
**Why**: where previous and new status meet.
```rust
let meta = self.hook_session(&session_dir)?;   // carries the previous activity_status
...
tddy_core::update_activity_status(&session_dir, &req.status)
    .map_err(|e| Status::internal(format!("failed to update activity status: {}", e)))?;
...
let change = record_pending_question(&session_dir, &req, asked)?;
self.publish_for_session(&sessions_base, &req.session_id, |label| {
    change.notification(&req, label, &product, now)
})
.await;
```

#### `packages/tddy-session-activity/src/session_watches/matcher.rs`
**Why**: how a record becomes a watch kind.
```rust
SessionNotificationSource::ActivityStatus => {
    if record.question.is_some() {
        return None;
    }
    match record.activity_status.as_deref() {
        Some("Done") => Some(Self::TurnFinished),
        Some("WaitingForInput") => Some(Self::WaitingForInput),
        _ => None,
    }
}
```

#### `packages/tddy-daemon-kernel/src/session_notification.rs`
**Why**: sources and the operator-skip predicate.
```rust
pub fn is_a_sessions_own(self) -> bool {
    matches!(
        self,
        Self::Message | Self::TrunkCommit | Self::WorkQueue | Self::GithubPr
    )
}
```

#### `packages/tddy-daemon-rpc/src/exec_tool/watch_wake.rs`
**Why**: the other idle definition.
```rust
pub fn orchestrator_is_idle(
    activity_status: Option<&str>,
    waits_on_its_own_question: bool,
    main_terminal_live: bool,
) -> bool {
    main_terminal_live
        && !waits_on_its_own_question
        && matches!(
            activity_status,
            None | Some("Done" | "WaitingForInput" | "Started" | "Ended")
        )
}
```

#### `packages/tddy-daemon-rpc/src/exec_tool/project_home/turn.rs`
**Why**: the send-turn action.
```rust
async fn send_session_message(&self, target: &SessionTarget, text: &str)
    -> Result<TurnDelivery, String> {
    let slot = self.turn_input_of(target)?;
    if !target.is_active {
        return Err(format!(
            "session {} is stopped: resume it with ResumeSession (optionally with this message)",
            target.session_id
        ));
    }
    self.refuse_while_waiting_on_an_answer(target)?;
```

#### `packages/tddy-daemon-rpc/src/exec_tool/project_home.rs`
**Why**: tool dispatch.
```rust
} else if is_project_home_watch_tool(&req.tool_name) {
    execute_project_home_watch_tool(self, home, &req.tool_name, &req.args_json).await
} else if is_project_home_turn_tool(&req.tool_name) {
```

### Findings

- The retired mechanism is self-contained in one module + one config section + one task + one host
  entry point + two acceptance suites + one feature doc.
- Status transitions are observable synchronously in `report_session_status_impl`; previous status is in
  `meta` before the write.
- Adding a watch kind touches `WatchKind` (+`ALL`/`as_str`/`of`), `WATCH_KINDS`, the operator-skip rule,
  and docs.
- Engine actions map 1:1 onto existing ports (turn, resume, post message, stop).
- n4 has a complete recent precedent (#1091) to copy, including the unbundle tripwire.
- A cron trigger needs a new external crate (ask).
