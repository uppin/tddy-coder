# Initial discovery — the daemon runs livekit 0.12.2, so a failed join no longer leaks its session (`#bounds` 2/14)

Companion of [2026-12-04-bounds-livekit-upgrade.md](./2026-12-04-bounds-livekit-upgrade.md). Exploration 1 is the streak's whole-work discovery, copied in
full on 2026-12-04; later sections are this node's own follow-up.

# Exploration 1 — whole-work discovery (copied)

Temporary, untracked. Copied into each node's `{slug}-initial-discovery.md` as Exploration 1.

## Combined conclusions

Verdicts per gap of `desktop-memory-log-analysis.md` (2026-12-04), confirmed in code at 174770510:

| Gap | Verdict | Node |
|---|---|---|
| LiveKit send/retry backlog | PARTLY: response queue bounded (256); unbounded process-wide roster outbox; publishers on ended connections retry 30×500 ms per frame; handler forwards outlive connections; `Room::close()` never called; reassemblers unbounded; client pending maps never evicted; SDK leaks a session per failed join (fixed upstream in 0.12.2, PR #1745) | n2, n9, n11, n12 |
| Room-snapshot listeners | REFUTED as a leak; bursts = `MissedTickBehavior::Burst` on the 500 ms tick + runtime-worker stalls (`CodebaseConnectionWatcher::offer`, snapshot fsync) | n5 |
| Coder retry storms | CONFIRMED: no failure classification; transcript follower polls `coder ssh` every 500 ms, no backoff; others back off but never give up | n10 (+ breaker/reset taken out: waits for #host-roster) |
| Git snapshots in `homes/` | CONFIRMED: 5 failing git commands per 2 s tick forever on a present-but-not-repo checkout | n4 |
| ListSessions polling | CONFIRMED: 2 s `setInterval`, no hidden pause, no in-flight guard, peer fan-out per poll | n7 |
| ReportAgentActivity | REFUTED as polling (2 per tool call); real cost = full bodies stored + whole JSONL re-read every 2 s | n3 |
| QueryBranch pool | CONFIRMED: 4 permits, parallel per-branch calls, refusals reset web backoff, degraded legs answer `Default` | n1 (visibility), n6 |
| Oversized activity | CONFIRMED: 8 KiB broadcast limit, full bodies, drop → `SequenceGap` → full reconcile | n3 |

Cross-cutting: no metric for memory/threads/queues/reconnects anywhere; `process_open_fds` is 0 on macOS;
Desktop has no registry and counts no RPC; SQLite (`rusqlite 0.32` bundled) and `sysinfo 0.33` are already
dependencies; `libc` exposes `proc_pidinfo`; tokio 1.52 exposes `num_alive_tasks`. Orchestrator tools need
no new RPC (tool-engine def + daemon port).

Operator decisions (2026-12-04): `tddy-limits` registry crate; store 60 s / 7 days / always on; livekit
0.7.47 → 0.12.2 as a node in the stack below the LiveKit fixes; new `WatchSessions` stream with the
daemon watching peers once; Coder breaker reset waits for `#host-roster`; QueryBranch pacing only (no
batching); metrics tools offered to orchestrators only.

## Exploration 0 — starting facts

- Source: `desktop-memory-log-analysis.md` (operator attachment, 2026-12-04).
- SQLite: `rusqlite = { version = "0.32", features = ["bundled"] }` already in `tddy-usage` and
  `tddy-semantic-index`; `sqlx 0.8 sqlite` in `tddy-session-catalog` and `tddy-model-registry`.
  No new external crate is needed for a SQLite store.
- `packages/tddy-metrics` exists: per-instance Prometheus registry (`prometheus-client 0.23`),
  `DaemonMetrics` with session starts, sessions active, RPC counts/durations, livekit rooms, open fds;
  served at `GET /metrics` on `metrics.listen`.

## Exploration 1 — Coder retry storms (gap 3) and git snapshots in homes/ (gap 4)

Explore subagent, read-only, HEAD 174770510.

### Gap 3 — CONFIRMED (structural)

No code classifies "workspace stopped" / "session expired" / "version mismatch"; no caller remembers a
failing workspace; no circuit breaker. Every attempt spawns ≥1 fresh `coder` process. Existing backoffs
are per-task, capped, never give up.

Transport (`tddy-remote-shell`):
- `src/coder.rs:227-250` `CoderShell::command` — each one-shot `exec` = `coder ssh --disable-autostart <ws> -- sh -c …`, spawned `:434-437`.
- `coder.rs:255-261,269-296` `exec_streamed` — `ssh` with ProxyCommand `coder ssh --stdio` → 2 processes per attempt.
- `coder.rs:378-386` `output_of` — no marker + non-zero → `RemoteShellError::Unreachable { detail }` (free text). Unit test `coder.rs:621-641` uses "workspace must be started".
- `src/error.rs:11-29` — Unreachable / TimedOut / Exited / Spawn; no sub-kind.
- `src/coder/remote_group.rs:35-63` `RemoteGroupGuard::drop` — a timed-out one-shot spawns a second `coder ssh` to kill the pgid.
- `src/lib.rs:59` `DEFAULT_EXEC_DEADLINE = 60s`; `coder/one_shot.rs:229-245` debug timings.

Shell resolution (`tddy-agent-launch`): `coder_target.rs:89-138` `shell_for_coder_target(_through)` builds a
new `CoderShell` and reads the vault per call; `tab_target_shell.rs:59-77`; `remote_agent_launch/target_tmux_location.rs:39-44,58-63` resolves per probe by design.

Callers:
1. Detach watcher — `tddy-cli-sessions/src/cli_session_manager/tmux_reattach.rs:148-217` `watch_until_gone`;
   `DETACH_WATCH_INTERVAL=10s` doubling to `DETACH_WATCH_MAX_INTERVAL=300s`, `DETACH_UNREACHABLE_GRACE=900s` (`:18-24`);
   `WatchBackoff` `tddy-cli-sessions/src/tmux_location.rs:208-260`. Never stops (past grace keeps probing at cap, `:144-147,199-213`).
   Warn per failure `:194-198`. One watcher per (session, terminal) (`Watchers.by_session`, `:36`), no dedup per workspace.
   Probe: `target_tmux_tab.rs:272-293` `target_tmux_session_lives` (`tmux has-session`). Started by
   `tddy-session-lifecycle/src/connection_service/svc_reattach_live_tmux_tabs/target_chains.rs:30-43,133-142,243-260`;
   startup re-attach `tddy-daemon/src/runtime/tasks.rs:349-356` → `tmux_reattach.rs:459-480`.
2. Hook-log follower — `tddy-agent-launch/src/log_follower.rs:304-357` `follow`; `REOPEN_BACKOFF=200ms`→`REOPEN_BACKOFF_MAX=30s` (`:38-43`),
   reset only on a delivered line; loops forever; each reopen = ssh + `coder ssh --stdio`; stderr unread. Started
   `remote_hook_follower.rs:358-386` from `opencode_cli_spawn/harness_followers.rs:36-68`, `target_chains.rs:63-117`.
3. Transcript follower — `log_follower.rs:362-404` `follow_polling`: fixed `POLL_INTERVAL=500ms` (`:45-47`), **no backoff**;
   `file_size` (`:408-420`) swallows errors → one `coder ssh` per 500 ms per follower against an unreachable target, silent.
   Started `transcript_follower.rs:135-160` from `harness_followers.rs:126-197`.
4. Follower lifetime gap — `harness_followers.rs:76-108` `stopping_followers_on_exit`: followers stopped only by session stop/delete.
5. Startup liveness — `remote_agent_launch/startup.rs:103-131` `kill -0` every ~50 ms, bounded by startup cap.
6. Ruled out: `host_tooling.rs:392-402` (cached `--version`), workspace listing is HTTP (`tddy-daemon/src/coder_workspace_source.rs:44`),
   codebase host watch (`svc_codebase_watch_wiring.rs:52-72`) in-memory, worktree-service target calls RPC-driven.

Unused signal: `tddy-host-service/src/coder_workspaces.rs:76-86` `CoderWorkspace::is_running()` (HTTP API), used only by its unit test.

Existing backoff utilities (no shared crate): `WatchBackoff` (cli-sessions), `REOPEN_BACKOFF` (agent-launch log_follower),
`REGISTRATION_RETRY` (`remote_hook_delivery.rs:290-356`), `RejoinBackoff` (`tddy-daemon-livekit/src/common_room_supervisor.rs:363-400`),
`BackoffState` (`tddy-supervisor/src/restart.rs:16-60`, pure, exponential + cap + budget), `PassphraseBackoff`
(`tddy-github/src/auth_service/vault/backoff.rs`), trunk feed `ERROR_BACKOFF_MS=60s`, sandboxed session backoff
(`tddy-sandbox-app/src/sandboxed_session.rs:87,818-870`), peer discovery fixed 2 s (`livekit_peer_discovery.rs:33`).

Fix homes: classification in `tddy-remote-shell` (`Unreachable` kind: WorkspaceStopped / AuthExpired / VersionMismatch /
Transport, parsed in `output_of`); shared memory/circuit breaker as a decorator `RemoteShell` keyed by `ShellAddress`
(pattern of `pinned_agent.rs` / `recorded.rs`), held by `TabTargetShell`; `WatchBackoff` parks on stopped/expired;
`follow_polling` gets backoff; `follow` gives up on those kinds; followers stop when the workspace stops.

Tests: `tddy-remote-shell/src/coder.rs:547-659`, `tests/coder_shell_acceptance.rs`, `shell_contract.rs`, `one_ssh_spawn_site.rs`;
`tddy-cli-sessions/src/tmux_location_tests.rs:78-123`; `tmux_reattach.rs` tests ~`:592`,`:638`;
`tddy-agent-launch/src/remote_agent_launch/target_tmux_location_tests.rs`, `target_tmux_tab_tests.rs`;
`tddy-agent-launch/tests/remote_hook_follower_acceptance.rs`, `transcript_follower_acceptance.rs`; `log_follower.rs` tests `:522+`;
`harness_followers.rs` tests `:202+`; `tddy-session-lifecycle/tests/remote_target_tmux_reconnect/mod.rs`,
`coder_target_session_acceptance.rs`, `claude_cli_tmux_reattach_acceptance.rs`; `coder_target.rs` tests `:140-346`.
None cover stopped-workspace classification or polling backoff.

### Gap 4 — CONFIRMED

Five git commands per tick: `tddy-worktree-service/src/worktree_measurement.rs:38-65` `snapshot_worktree_within`:
`git rev-parse HEAD` (:42), `git rev-parse --abbrev-ref HEAD` (:43-47), `git diff --numstat HEAD` (:69-75),
`git status --porcelain` (:80-85); then `tddy-daemon-livekit/src/session_room.rs:2283-2284` → `seed_uncommitted_state`
(`:2416-2456`) → `write_wip_tree_by` `:69-79`: `git rev-parse --absolute-git-dir` fails → warn, empty. `previous_wip_tree`
set only on success (`:2449-2450`) → retried every tick. `git_output` (`worktree_measurement.rs:125-200`) nulls stderr; warn
`snapshot_worktree: {reason}` (`:103-112`); doc `:27-28` "snapshots as empty … try again next tick" by design.

Cadence: `SessionRoomPoll::run` `session_room.rs:2230-2290`; `session_room.poll_interval_ms = 2000`
(`tddy-daemon-kernel/src/config/timings.rs:47-49`), git budget 5 s (`:62`). `LocalCheckout::measure` (`:1946-1966`) checks only
`worktree_root.is_dir()`; missing → `Measurement::Gone` stops the loop (`:2265-2271`); present-but-not-git → empty `Taken`
forever. Also measured at room open (`:1302`) and in `GetWorktreeSnapshot` (`tddy-agent-launch/src/session_coordinate_handlers.rs:271-293`).

Why homes/: room checkout = `metadata.repo_path` (`tddy-agent-launch/src/facilitation.rs:41-53` `facilitated_checkout`);
project-home/orchestrator sessions use the per-session home worktree `<repo>/.worktrees/<project_id>/homes/<session_id>`
(`tddy-worktree-service/src/home_worktree.rs:46-55`, created by `git worktree add --detach` `:99-142`; callers
`cli_session_worktree.rs:154-200`, `orchestrator_start.rs:123`). Inference (unverified): "not a git repository" there most
likely means a `.git` file pointing at a pruned `<repo>/.git/worktrees/<name>` — worktree pruned, directory survived;
an already-hosted room keeps polling.

Reusable detection: `tddy-session-worktree/src/git_head.rs:86-101` `git_dir_of` (no subprocess; doesn't yet check the
gitdir exists), `home_worktree.rs:155-170` `is_linked_worktree_of`.

Fix homes: `session_room.rs` (`LocalCheckout::measure`, `SessionRoomPoll::run`, `seed_uncommitted_state`) and/or
`worktree_measurement.rs`. Tests: `worktree_measurement.rs:200-267`, `tddy-daemon-livekit/tests/worktree_activity.rs:427-480`,
`session_activity_wiring_acceptance.rs:191`, `session_activity_delta_acceptance.rs:407`, `session_room.rs` unit tests `:2740+`,
`tddy-livekit-compat-tests/tests/session_room_livekit_acceptance.rs:142`. No test covers a poll loop over a non-git dir.

Inspected paths and greps: see the subagent's dump (tddy-remote-shell coder.rs/remote_group/one_shot/error/lib/contract;
tddy-agent-launch coder_target, log_follower, transcript_follower, remote_hook_follower, remote_hook_delivery, tab_target_shell,
opencode_cli_spawn/*, remote_agent_launch/*, facilitation, session_coordinate_handlers, cli_session_worktree, jail_launch,
orchestrator_start; tddy-cli-sessions tmux_location, tmux_reattach; tddy-session-lifecycle target_chains, svc_codebase_watch_wiring,
svc_reachable_sessions, session_room_opening; tddy-daemon runtime/tasks; tddy-host-service coder_workspaces, host_tooling;
tddy-worktree-service worktree_measurement, home_worktree; tddy-daemon-livekit session_room, session_reach; tddy-session-worktree git_head;
tddy-daemon-kernel config/timings). Patterns: `Command::new("coder")`, `workspace must be started|backoff|exponential`, `CoderShell`,
`shell_for_coder_target`, `RemoteShellError::Unreachable`, `TmuxLocation`, `follow_transcript`, `tokio::time::(interval|sleep)`,
`must be started|signed out|version mismatch|circuit`, `is_running()`, `snapshot_worktree`, `homes/`, `not a git|is-inside-work-tree`,
`seed_uncommitted_state`. Log-volume mappings (≈17 watchers ⇒ 10.4k; 2,915 ticks ≈ 1.6 h room time) are arithmetic inferences.

## Exploration 2 — metrics, SQLite patterns, config, orchestrator tools, background tasks

Explore subagent, read-only, HEAD 174770510.

Top facts: `process_open_fds` reads 0 on macOS (`/proc/self/fd`); RPC metrics cover only the HTTP web listener; a new
orchestrator tool needs no new proto RPC (tool-engine def + daemon port via `ExecToolService/ExecuteTool`).

### tddy-metrics
- `src/lib.rs` (260 lines): `StartResult` :25, `RpcCall` :32, `DaemonMetrics` :71 (registry, session_starts, sessions_active,
  rpc_requests, rpc_durations, livekit_rooms, open_fds); `new` :84, `session_started` :152, `set_sessions_active` :162,
  `rpc_completed` :170 (buckets 5 ms–10 s :61-67), `set_livekit_rooms_connected` :182, `encode` :189 (samples fds first);
  `MetricsServer` :212 `bind` :219 `local_addr` :225 `serve` :232 (`GET /metrics`, else 404). No snapshot/iteration API — only text.
- Construction: `tddy-daemon/src/runtime/build_context.rs:102-105` only when `metrics:` config present; field `runtime.rs:200`;
  `main.rs:160-171` binds/spawns the server, `:229-233` awaits after `run_server`; `runtime/mount.rs:115` `.with_metrics`.
  Desktop (`tddy-desktop/src-tauri/src/lib.rs:323-349`) calls `runtime::build`, wraps `daemon.entries` in bare
  `MultiRpcService::new` (:344) — no MetricsServer, RPCs not instrumented.
- `count_open_fds` `lib.rs:197-208` reads `/proc/self/fd` → 0 on macOS; test `tests/endpoint.rs:133-145` asserts ≥3 under
  `#[cfg(unix)]` → should fail on darwin. macOS pattern: `tddy-livekit-compat-tests/tests/webrtc_runtime_bounded.rs:81-112`
  (threads: `/proc/self/task` or `ps -M -p <pid>`; fds: `/proc/self/fd` or `/dev/fd`).
- Call sites: session starts `tddy-agent-launch/src/harness_profile_request.rs:40-47` (registry via `launch_ports.rs:197`,
  filled at `tddy-session-lifecycle/src/connection_service/handler_state.rs:282` from `svc_metrics_wiring.rs` — `with_metrics` :12,
  `pub(crate) fn metrics()` :18). RPC: `tddy-rpc/src/instrumented.rs` (`InstrumentedRpcService` :20, `record` :36, `code_of` :49),
  wrapped only at `tddy-daemon/src/server.rs:84-93` (web listener :124). Not instrumented: common-room roster
  (`common_room_supervisor.rs:445`), agent tool sockets (`tddy-daemon-kernel/src/agent_tool_sockets.rs:483`), local UDS, desktop.
  `set_sessions_active` / `set_livekit_rooms_connected`: no production caller. LiveKit reconnects: no counter, only logs
  `livekit_peer_discovery.rs:1265-1282`.
- Tests: `tddy-metrics/tests/endpoint.rs` (5), `tddy-daemon/tests/metrics_endpoint_acceptance.rs` (3),
  `tddy-daemon-kernel/tests/metrics_config_unit.rs` (4), `instrumented.rs` unit tests.
- Docs: `packages/tddy-metrics/docs/changesets/2026-11-26-daemon-metrics-endpoint.md` (PR #1046, `#fs-port` 2/13),
  `docs/dev/changesets/2026-11-26-daemon-metrics-endpoint.md`, `docs/ft/daemon/daemon-settings.md:128-139`,
  `docs/ft/daemon/changelog/2026-11-26-daemon-metrics.md`.
- No sampler loop for memory/threads/RSS anywhere. `sysinfo = "0.33"` is a workspace dep (`Cargo.toml:140`): users
  `tddy-host-service/src/host_stats.rs` (`HostStats` :59, `SysinfoHostStats` :100, disks via `select_mount_for_path` :35) and
  `tddy-cli-sessions/src/process_start.rs:26-40` (per-process refresh; `Process::memory()` gives RSS). No libproc/procfs/mach2/
  getrusage/tokio-metrics.

### SQLite patterns
| Crate | Library | Open | File | Schema | Retention |
|---|---|---|---|---|---|
| tddy-usage `src/sqlite.rs` | rusqlite 0.32 bundled | read-only + busy_timeout 200 ms | agents' DBs | reader | none |
| tddy-semantic-index `src/store.rs` | rusqlite 0.32 bundled+blob | `Connection::open` + `CREATE IF NOT EXISTS`, `Mutex<Connection>` | `<session_dir>/semantic-index.db` | IF NOT EXISTS | none |
| tddy-session-catalog `src/store.rs` | sqlx 0.8 | WAL pool, busy 5 s, max 5 | `<session_dir>/catalog.db` | IF NOT EXISTS + meta | none |
| tddy-model-registry `src/store.rs:130-170` | sqlx 0.8 | WAL pool + fk; 0600 via `tddy_fs::Fs` | `<tddy_data_dir>/models.db` (`open_shared.rs:21-31`) | ensure_schema | none |

No SQLite rotation/retention anywhere. Precedents: `tddy-log/src/log_backend.rs:728-797` `rotate_log_files` (timestamped names,
keep `max_rotated` default 5); `project_notification_log.rs:64` cap 1,000; `tddy-task/src/registry.rs:11-13` cap+TTL (`evict_over_cap` :210).
`#fs-port` rule: `tests/fs_port.rs` with `tddy_fs::testing::direct_disk_io_in` flags `std::fs`/`tokio::fs` in `src/`; use
`tddy_fs::Fs` (`read_dir`, `remove_file`, `metadata`, `create_dir_all_with_mode`, `rename`, `tddy-fs/src/lib.rs:56-105`);
`rusqlite::Connection::open` not flagged.

### Data dir and config
- `tddy-daemon/src/runtime/env.rs:74-93` `tddy_data_dir_for`: `TDDY_DATA_DIR` → `config.tddy_data_dir` → debug `tmp/.tddy` → `$HOME/.tddy`.
  `self.identity.keys.tddy_data_dir` in BuildContext. No `metrics/` dir yet.
- `tddy-daemon-kernel/src/config.rs`: `DaemonConfig` :69-226 `deny_unknown_fields`; `metrics: Option<MetricsConfig>` :74-76;
  `MetricsConfig { listen: SocketAddr }` :361-367 (required, deny_unknown_fields); `check_metrics_listen` :374-389 (called `main.rs:85-90`).
  New key pattern: serde default + `fn default_*`, `impl Default` :234-276, clamping accessor, optional env override
  (`config/env_overrides.rs`), optional floor validation, tests, document in `dev.daemon.yaml` (:33-38) and `daemon-settings.md`.

### Orchestrator tools
- Def: `tddy-tool-engine/src/<family>_tools.rs` (`NAME` consts, `*_tool_defs()`, `is_*_tool`, port trait `XxxToolPort: ProjectHomePort`
  with refusing defaults, `execute_xxx_tool(port, home, name, args) -> ToolOutcome`); `ToolDef` `catalog.rs:9-13`.
- Catalogue: `project_home_catalogue.rs` `is_project_home_tool` :61-105, `project_home_tool_defs_with` :276-292,
  `session_offered_catalog_for` :178, `SessionToolRole` :139; execute gate `read_only.rs:24`.
- MCP: `tddy-tools/src/exec_tool_admission.rs:68-87` registers all project-home defs; `tools/list` filtered by `ListExecTools`.
- Wire: `tddy-service/proto/exec_tools.proto` `ExecToolService` — no new RPC needed.
- Daemon: `tddy-daemon-rpc/src/exec_tool.rs` `ExecToolRpcHandler::from_host` (~:163); dispatch `exec_tool/project_home.rs` ~:178,
  `DaemonProjectHome` ~:396; port impl submodule pattern `exec_tool/project_home/automations.rs`.
- Wiring: `DaemonSessionHost` builder `with_xxx` + pub accessor in `tddy-session-lifecycle/src/connection_service/svc_xxx_wiring.rs`
  (see `svc_automations_wiring.rs`), wired in `tddy-daemon/src/runtime/mount.rs:111-119`. `DaemonSessionHost::metrics()` is `pub(crate)`.
- Example #1097 (`e6419cfdc`, automations tools, no proto) touched: new crate, tool-engine (`automation_tools.rs`, lib.rs,
  `project_home_catalogue.rs`, `read_only.rs` test list, `tests/automation_tools.rs`), daemon-rpc (`exec_tool.rs`, runner,
  `project_home.rs`, `project_home/automations.rs`, `families.rs`, acceptance test, `project_home_session_tools_acceptance.rs:537`,
  `tests/support/mod.rs`), session-lifecycle (`connection_service.rs`, `svc_automations_wiring.rs`, `svc_host_builders.rs`),
  daemon (`mount.rs`, `open_shared.rs`), tddy-tools (`exec_tool_admission.rs` test list :191).
  Three hard-coded offered-tool lists: `tddy-tool-engine/src/read_only.rs` tests (~:133), `tddy-tools/src/exec_tool_admission.rs`
  tests (~:191), `tddy-daemon-rpc/tests/project_home_session_tools_acceptance.rs` (~:537).
- Tripwire: `tddy-service/tests/unbundle_service_split.rs` `RESIDUAL_METHODS: [&str; 29]` (:608-638), enforced by
  `connection_service_ends_at_exactly_the_residual` (:703-738) over session/project/demo_vm/local_token protos. A new
  service file is not guarded there; `tddy-daemon/tests/unbundle_endpoint.rs` keeps tddy-daemon's module list closed.

### Background tasks
- `RuntimeTasks` `tddy-daemon/src/runtime/tasks.rs:45-65`, assembled `build_context.rs:86-97`; `spawn` :259-282; `abort_all` :230-241
  (main.rs :242, desktop `DaemonShutdown`). Periodic precedents: `spawn_lsp_idle_reaper`, `spawn_index_daemon_reaper` (:296-323,
  interval 60 s), `spawn_relay_idle_monitor`. No cancellation token. Loops outside `RuntimeTasks`: automation runner
  (`tddy-daemon-rpc/src/exec_tool/automation_runner.rs:399-430`), watch waker, notification relay, metrics server.
- `tddy_task::TaskRegistry` (`tddy-task/src/registry.rs`) — `list().len()` is the task-count source; `mount.rs:68`.
  Tokio task counts untracked. (Note: `#host-roster` 1/10 #1120 adds a task log — in flight.)
- Queue candidates: bounded `livekit_peer_forwarder.rs:147` (`STREAM_RELAY_DEPTH`), `session_notification_subscribers.rs:38`,
  `watch_wake.rs:86,201`, `automation_runner.rs:78`; unbounded `agent_room_ports.rs:51` (outbox), `livekit_service.rs:99`,
  `common_room_supervisor.rs:678`, `peer_forwarding.rs:304`, `exec_tool/ports.rs:87,135`.

## Exploration 3 — web polling (gap 5), QueryBranch (gap 6), oversized activity (gap 7)

Explore subagent, read-only.

### Gap 5 — ListSessions CONFIRMED; ReportAgentActivity REFUTED as polling
- `tddy-session-web/src/sessionManager.ts:37` `REFRESH_INTERVAL_MS = 2000`; `:55` `setInterval`; `:213` `listSessions({ includePeers: true })`;
  `refresh()` :111-124 no in-flight guard; no visibility pause (unlike `createPoller`). Extra pulls via `requestSessionsRefresh()`
  (`lib/sessionsRefreshBridge.ts:23`, called from `useSessionCloses.ts:179`, `useSessionsDrawerScreenActions.ts:125`,
  `useSessionsDrawerPaneActions.ts:167`, `useSessionsDrawerDeleteSelection.ts:111`, `SessionInspectorDrawer.tsx:195`).
- One poller per tab: `useSessionManager` → `useSessionsDrawerSessionList.ts:52` → `SessionsDrawerScreen.tsx:190`; default route
  `tddy-web/src/app/App.tsx:226/228`. 71k/51 h ≈ 0.39/s ≈ one tab at 0.5/s open ~77 % of the time.
- Peer fan-out: `tddy-agent-launch/src/peer_session_listing.rs:1-13,44-72` — every `includePeers` poll re-issues ListSessions to
  every eligible peer daemon, deadline 3 s (:25).
- Cost: `session_coordinate_handlers.rs:50-104` (+ enrichment :443-492) — a blocking job reading every session dir, per-session yaml,
  cached PR, agent inference. Same blocking pool as QueryBranch (`blocking_lane.rs:5-7` records a ListSessions timeout incident).
- No push alternative for the list (`session.proto:24-69` unary only). Streams that could drive a refresh:
  `ActivityService.StreamSessionNotifications` (`activity.proto:41`, used by `useSessionNotifications.ts`), common-room presence.
- Tests: `sessionManager.test.ts`, `cypress/component/SessionsDrawerVisibleErrorsAcceptance.cy.tsx` (`cy.tick(REFRESH_INTERVAL_MS)`),
  `sessionRuntimeRegistryMetadataMerge.test.ts`, `tddy-web/cypress/support/rpc/connectionRpcs.ts:66`, `daemonSessionHostBackend.ts:161`,
  `tddy-session-lifecycle/tests/list_sessions_enriched.rs`, `list_sessions_managed_codebase_acceptance.rs`,
  `list_sessions_unit_tests.rs`, `tddy-daemon-rpc/tests/cross_host_watch_acceptance.rs`. None cover hidden pause / single in-flight.
- Fix: `createPoller` (`tddy-react-commons/src/async/poller.ts`) gives visibility pause, in-flight guard, `nextIntervalMs`; or
  event-driven refresh with a slow fallback; optionally coalesce peer answers.
- ReportAgentActivity: `tddy-tools/src/session_hook.rs:126-160,234-250`, once per Pre/PostToolUse (`hook_request.rs:137-142`);
  hooks for every tool (`claude_hooks.rs:87-97`, `muse_hooks.rs:25`); other entries `remote_hook_follower.rs:641`,
  `remote_hook_delivery.rs:97-99`, `jail_host_bridge.rs:185`. 31k/51 h ≈ 15.5k tool calls — event-driven, no timer.
  Daemon cost `tddy-session-activity/src/service/hook_reports.rs:268-471`: `append_agent_activity` writes full input+result to
  `agent-activity.jsonl` (:415) with no truncation (feeds gap 7); notifications on pre and post (:448-458).

### Gap 6 — QueryBranch CONFIRMED
- `tddy-daemon-rpc/src/work_queue/blocking_lane.rs`: Semaphore `try_acquire_owned`, keyed coalescing, no queue; `:130`
  `QUERY_BRANCH_PERMITS = 4`; `:141-150` one semaphore across four lanes; `:66-73` refusal warn + `Status::unavailable`.
  Permit held until job finishes even after caller gives up (`spawn_worker_request_timeout` default 300 s, `config.rs:17-18`).
- Handler `branch_reads.rs:24-82`: legs sequential; session leg (:89-121) `find_session_owning_branch` scan per branch; worktree
  (:130-153); remote (:162-194); base-sync `pr_status.rs:109-147` cached via `base_sync_cache` (`branch_legs.rs:9-19`); PR leg via
  GitHub inbox (`pr_status.rs:49-104`). Session leg `?` (:50) fails the call; worktree/remote legs swallow refusal and return
  `Default` — a busy lane can show wrong values.
- Caller `tddy-workqueue-web/src/useQueryBranch.ts:60-178`: per `WorkQueueView` (`WorkQueueView.tsx:175`), one call per branch per
  round in parallel (`:136` `Promise.all`). Cadence `queryBranchPacing.ts` 5 s → 15/30/60 s after 3/6/12 unchanged rounds, hidden pause.
  On refusal `catch { return null }` (:151-154); fingerprint (:131-134,158-160) includes nulls/defaults, so refusals reset
  `unchangedPolls` and backoff never engages.
- Prior record: `docs/dev/todo/2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md`. `queryBranchPacing.ts:5-8` records 29k refusals earlier.
- Tests: `blocking_lane_unit_tests.rs` (3), `tests/query_branch_resolution_acceptance.rs`, `orchestrator_repo_root_resolution_acceptance.rs`,
  `tddy-worktree-service/tests/base_sync_cache_unit.rs`, `branch_owner_unit.rs`, `queryBranchPacing.test.ts`, `branchQueries.test.ts`,
  Cypress `PrStackPollThrottleAcceptance.cy.tsx`, `PrStackBranchQueryAcceptance.cy.tsx`, `PrStackLiveStatusAcceptance.cy.tsx`,
  `PrStackBaseSyncStatusAcceptance.cy.tsx`, `WorkItemGroupRowsAcceptance.cy.tsx`. None cover refusals defeating backoff or degraded legs.

### Gap 7 — oversized activity CONFIRMED
- `tddy-livekit/src/broadcast.rs:22` `MAX_BROADCAST_PAYLOAD_BYTES = 8 * 1024`; `:120-125` `PayloadTooLarge`; doc :108-114 refused,
  never chunked, by design. RPC chunk budget `chunking.rs:31` 60,000.
- Producer: session-room poll broadcasts each new `agent-activity.jsonl` row on `session.activity`
  (`tddy-daemon-livekit/src/session_room.rs:2581-2629`, topic :1465); `tddy_service::agent_activity_to_proto` (`tddy-service/src/lib.rs:429-446`)
  copies full input/result.
- Rejected = dropped + warn (`:2622` marked before publish, `:2624-2628`), never retried.
- Consumers: `tddy-session-sync/src/sync.rs:281-315`, `attach.rs:283`, `tddy-session-agents/src/session_agent_clone.rs:582,1018-1050` —
  read only `activity_seq`, `call_id`, `status` (`sync/delta.rs:54-77`). A drop can cause `SequenceGap` (`mirror.rs:180-185`) →
  full reconcile from the WIP ref (`sync.rs:311-314`) — a git fetch. Web Activity pane uses `StreamSessionActivity` (chunked), not the topic.
- Same loop: `session_room.rs:2548-2551` `TODO(session-room): read only what was appended since the last tick` — whole JSONL re-read every 2 s.
- Prior record: `docs/dev/todo/2026-10-24-session-room-activity-broadcast-over-8k-dropped.md`.
- Fix: broadcast frame carries metadata only (call_id, tool_name, status, times, head_commit, activity_seq, changed_paths + byte
  counts/truncated flag), size-guard `changed_paths`; precedent `GetAcpToolCallDetail` lazy bodies.
- Tests: `tddy-livekit-compat-tests/tests/broadcast_and_room_metadata.rs:156-190`, `session_room_livekit_acceptance.rs:288`,
  `tddy-daemon-livekit/tests/session_activity_attribution_acceptance.rs`, `session_activity_delta_acceptance.rs`,
  `session_room_wiring_acceptance.rs`, `tddy-session-sync/tests/sync_acceptance.rs`.

Inspected paths and grep patterns for explorations 2–3: see the subagents' dumps (protos session/activity/work_queue/remote; web
sessionManager, useSessionsDrawerSessionList, sessionsRefreshBridge, SessionsDrawerScreen, App.tsx, useCreateSessionCatalogs,
HostDocumentPicker, useSessionNotifications, useQueryBranch, queryBranchPacing, branchQueries, WorkQueueView, poller.ts,
SessionWorkQueueTab, useSessionActivity; Rust session_coordinate_handlers, peer_session_listing, session_hook, hook_request,
hook_reports, claude_hooks, remote_hook_*, blocking_lane, branch_reads, branch_legs, pr_status, broadcast, chunking, session_room,
agent_room_ports, tddy-service lib.rs, session-sync sync/delta/mirror, session_agent_clone; metrics/SQLite/config/tool-engine/
daemon-rpc/tasks files listed in Exploration 2).

## Exploration 4 — LiveKit send/retry backlog (gap 1) and room-snapshot listeners (gap 2)

Explore subagent, read-only. SDK livekit 0.7.47 (Cargo.lock:6582), livekit-api 0.5.2, read from ~/.cargo/registry.

### Gap 1 — PARTLY CONFIRMED
RPC response queue bounded (256). Real growth points: (1) one unbounded roster-broadcast outbox drained serially through a
30-retry publisher; (2) response publishers that never get a new participant after the connection ends → every frame ≥15 s
failing (likely source of the 814 lines); (3) per-request handler tasks outliving the connection; (4) ClientEngine pending maps
never evicted (recorded); (5) Rooms dropped without `close()`; (6) one leaked SDK session per failed join (recorded, deferred).

- `tddy-livekit/src/participant/publisher.rs:44-65` `SharedPublisher::publish_data`: 30 attempts × ≥500 ms →
  `Err("publish_data failed after 30 retries during reconnection")`. SDK `lp.publish_data` awaits `reconnecting_lock.read()`
  (`rtc_engine/mod.rs:293-303,740-753`); closed engine → "engine is closed" at once.
- Participant set once, never replaced: `SharedPublisher::update` only in `connect_for_reconnect` (`participant.rs:173-175`);
  `LiveKitParticipant::join` builds a new publisher + drain per call (`participant.rs:290-295`); comment "Long-lived: survives every
  reconnect" is stale. Callers: reconnectable response drain (`publisher.rs:126-170`), `BroadcastPublisher::for_connection`
  (`broadcast.rs:96-104,142-145`) used by session rooms (`session_room.rs:1458-1464`). Drain serial across peers; stops at the first
  failed frame of a chunked message (`publisher.rs:139-145`), leaving partial messages on receivers.
- set_metadata: SDK `local_participant.rs:55` `REQUEST_TIMEOUT = 5s`, `:475-503`. SDK leaks per timeout: `rtc_session.rs:2364-2367`
  `pending_requests` oneshot removed only on answer (`1409-1411`); signal queue `signal_client/mod.rs:169,546-576` unbounded while reconnecting.
  Daemon call sites: discovery advertisement `livekit_peer_discovery.rs:90-94`, `1019-1070` (errors at debug), `1082-1156`
  (`advance_daemon_adv_publish_on_tick` warns after budget, default 60 s); watch-driven metadata `tddy-livekit/src/participant.rs:54-92`
  (:88 `warn!("LiveKit set_metadata failed: {}")` — likely the 559 lines), terminal exposure republish every 30 s per terminal
  (`tddy-daemon-livekit/src/terminal_exposure.rs:23,108-132`); `serve.rs:22-62` loops only in tddy-coder (never aborted when `run()` ends).

| Location | Structure | Bounded? |
|---|---|---|
| `tddy-livekit/src/participant.rs:117,138,292` | `mpsc::channel(OUTGOING_QUEUE_CAPACITY=256)` responses | bounded; handlers block on send (`server_engine.rs:336-338,443,465,484`) |
| `tddy-daemon-livekit/src/agent_room_ports.rs:48-63`, `session_room.rs:1136-1145` | `unbounded_channel::<QueuedBroadcast>()` process-wide roster outbox, one drain awaiting SharedPublisher | **UNBOUNDED**; `RoomBroadcast::publish` (`agent_room_ports.rs:18-43`) returns Ok at once; items hold `Arc<BroadcastPublisher>` (keeps dead LocalParticipant alive); one stuck room blocks every session's broadcasts |
| `tddy-livekit/src/participant.rs:104`, `serve.rs:158-160` | `pending_data: VecDeque` | unbounded, only while zero remotes |
| `tddy-livekit/src/participant/serve.rs:67-68` | `reassemblers` HashMap per identity | never pruned |
| `tddy-livekit/src/chunking.rs:158-197` | `ChunkReassembler.pending` | no eviction; `total_chunks` uncapped (also `client.rs:70`, `client_factory.rs:110`) |
| `tddy-rpc/src/server_engine.rs:47,57-71` | `PeerForwards` + spawn per request | pruned on completion/peer disconnect; no `Drop` — when our connection ends forwards keep running |
| `tddy-rpc/src/server_engine.rs:256,360` | bidi `input_tx` channel(64) sent while holding a lock from the event loop | bounded; can stall the event loop |
| `tddy-rpc/src/client_engine.rs:24-25,105-145` | `pending_unary`, `pending_streams` | no eviction on caller timeout — `docs/dev/todo/2026-11-07-rpc-dropped-call-leaves-pending-entry.md` |
| `tddy-daemon-kernel/src/peer_forwarding.rs:294-304` | unbounded stream relay | unbounded by design |
| `tddy-daemon-livekit/src/livekit_peer_forwarder.rs:22,141-160` | channel(32) | bounded |
| `tddy-livekit/src/broadcast.rs:181-216`, `room_connector.rs:142-153` | unbounded per subscriber | ends on receiver drop |
| SDK `utils/observer.rs:45-52` | Dispatcher Vec of unbounded senders | pruned lazily; cleared on `close()` |

- Work keeps being accepted: `serve.rs:192-202` → `ServerEngine::on_request` → `spawn_dispatch` task per request
  (`server_engine.rs:317-343`); only spawned tasks block → task count grows while publishing stalls. Retries are inline, not per message.
- Reconnect: common-room RPC participant `common_room_supervisor.rs:433-490` rejoin backoff 1→30 s (`363-402`); each `join()` new
  engine/publisher/drain, the old drain lives on while handlers hold `outgoing_tx`. Discovery `livekit_peer_discovery.rs:847-893` retries
  2 s / 6 s, closes on disconnect (`1251`,`1329`), aborted in `RunningCommonRoom::disconnect` (`common_room_supervisor.rs:503-521`).
- SDK `Room` has no `Drop` (`room/mod.rs:443-445`); `room_task` waits on `close_rx` (`804`,`936-966`). tddy-livekit never calls
  `Room::close()`. `SessionRoomTask::drop` (`session_room.rs:1196-1208`) comment is inaccurate. Session rooms never rejoin
  (`session_room.rs:1479-1492` `// TODO: rejoin instead`); their BroadcastPublishers stay registered until `close()` (`1593-1597`,`1629-1680`).
- Desktop quit: `abort_all` (`tddy-daemon/src/runtime/tasks.rs:242-245,283-285`) aborts `supervisor.run()`; `RunningCommonRoom` dropped
  without `disconnect()`, its JoinHandles detached (`tddy-desktop/src-tauri/src/lib.rs:396-412`).
- OAuth tunnel `oauth_loopback_tunnel.rs:96-103` subscribes + `RpcClient::new_shared` per TCP connection; loop `client.rs:66-121` ends only
  with the room's event stream.
- PR #899 (32e480781) pinned the libwebrtc runtime (`tddy-livekit/src/webrtc_runtime.rs`, called `participant.rs:132,167`,
  `client_connect.rs:56`, `livekit_peer_discovery.rs:967`); fixed threads/fds only. Test now at
  `tddy-livekit-compat-tests/tests/webrtc_runtime_bounded.rs` (todo cites old path). #789 (ea590edc8) gather ICE once.

### Gap 2 — REFUTED as a listener leak; bursts explained (CONFIRMED)
- `CommonRoomPeerRegistry` `livekit_peer_discovery.rs:381-388` holds a map, no listener list. `sync_from_room` (`419-434`) →
  `apply_snapshot` (`461-480`) logs "synced N remote daemon(s)" (`475-478`); `clear()` `555-559`.
- Triggers: loop start (`1176`), 500 ms tick (`1211-1229`), ParticipantConnected/Disconnected (`1283-1303`). One loop per connected common
  room (`common_room_supervisor.rs:303-313`), aborted on reconfigure (`506-508`). `spawn_common_room_discovery_task`
  (`tddy-daemon/src/runtime/tasks.rs:94-118`) tests only.
- Bursts: `meta_tick` uses `MissedTickBehavior::Skip` (`1205-1207`) but the 500 ms `tick` (`1211`) uses default Burst, and the same
  select branch awaits `advance_daemon_adv_publish_on_tick` → `set_metadata` (≤5 s). A stall replays missed ticks back to back.
  12 lines in 2 ms ≈ 6 s stall; 100–360 per second ≈ 50–180 s stalls → points at runtime starvation (hypotheses):
  `CodebaseConnectionWatcher::offer` blocks a worker with `std::thread::scope(...).join()` around a fresh current-thread runtime
  (`tddy-session-activity/src/codebase_connection.rs:538-550`), reached from `on_peers`/`settle` each tick; host-registry
  `record_snapshot` file write + fsync on the worker (`livekit_peer_discovery.rs:485-499`); desktop quit `block_on`
  (`tddy-desktop/src-tauri/src/lib.rs:402`, `bounded_shutdown.rs:1-4`). Contrast `livekit_rooms_stream.rs:163` sets Skip.
- Small never-pruned items: `client_factory.rs:46-49,61-72` `registry_table` entry per distinct `Arc<Room>` (per discovery reconnect);
  OAuth tunnel subscriber tasks; `CodebaseConnectionWatcher` maps pruned in `settle` (`codebase_connection.rs:483-501`).

Tests: unit `common_room_supervisor.rs` (from 538), `livekit_peer_discovery.rs` (from 1457), `webrtc_runtime.rs:35-69`,
`participant.rs:421-481`, `chunking.rs` (from 214); compat `tddy-livekit-compat-tests/tests/` (`webrtc_runtime_bounded`,
`common_room_rpc_participant_rejoin_repro`, `common_room_set_metadata_handshake_repro`, `common_room_duplicate_identity_repro`,
`common_room_integration_status`, `livekit_peer_daemons_acceptance`, `rpc_client_factory`, `forward_to_peer_shared_registry`,
`rpc_scenarios`, `broadcast_and_room_metadata`, `session_room_livekit_acceptance`, `room_connector`); `tddy-room-testkit/tests/hub_room.rs`,
`tddy-daemon/tests/common_room_key_trust_acceptance.rs`, `multi_host_acceptance.rs`, `staging_forwarding_acceptance.rs`.
Not covered: SharedPublisher backlog, outbox growth, ClientEngine eviction, reassembler eviction, forwards outliving the connection,
Room dropped without close, discovery interval burst.

Inspected: tddy-livekit participant/publisher/serve/broadcast/client/client_factory/client_connect/room_connector/webrtc_runtime/chunking;
tddy-daemon-livekit common_room_supervisor, livekit_peer_discovery, livekit_peer_forwarder, oauth_loopback_tunnel, agent_room_ports,
terminal_exposure, session_room; tddy-rpc server_engine, client_engine; tddy-daemon-kernel peer_forwarding; tddy-session-activity
codebase_connection; tddy-daemon runtime/tasks, build_context, server; tddy-desktop lib.rs, bounded_shutdown; tddy-coder-cli
livekit_participant_host; SDK room/mod, observer, local_participant, rtc_engine/mod, rtc_session, signal_client/mod. Greps:
`during reconnection|failed after`, `CommonRoomPeerRegistry`, `unbounded_channel|mpsc::channel(|tokio::spawn|set_missed_tick|interval(`,
`QueuedBroadcast|RoomBroadcast`, `impl.*Drop for`, `room.close`, `set_livekit_rooms_connected|rpc_completed`, `MissedTickBehavior`.


## Exploration 5 — node follow-up (pass 1)

Upstream research (2026-12-04, web):

- livekit/rust-sdks PR #1745 "Close signalling when a connect is cancelled" — merged 2026-11-27 into `main`
  (merge `fdb91025e`), released in **livekit 0.12.2** (2026-12-02, release PR #1742). Fixes (a) `SignalStream`
  reader/writer tasks detached while awaiting the join response, (b) the signal task keeping the transport
  alive after a dropped `RtcSession` — "also covers the error paths that drop a session without close, such
  as a failed `wait_pc_connection` in a full reconnect". Does **not** mention `pending_requests` oneshots after
  a request timeout, nor the unbounded signal queue while reconnecting.
- CHANGELOG: 0.10.1 a join/reconnect response timeout closes the WebSocket; 0.11.0 fixes remote participant
  and track leaks on room close; 0.12.0 cancels pending publisher negotiations on close; 0.9.5 `Room::close`
  leaves Disconnected and emits the event; 0.9.6 RPC replies just after a leave no longer fail.
- crates.io versions: 0.12.2 (2026-12-02), 0.12.1, 0.12.0, 0.11.0, 0.10.1, 0.10.0, 0.9.x, 0.8.x; 0.7.53
  (2026-07-17) is the newest 0.7. Breaking-change sections: 0.10.0 (non-exhaustive events, data-stream options
  split), 0.11.0 (`TransportError::ResponseTooLarge`, RPC error code), 0.12.0 (semconv, request-message fields);
  0.8.0/0.9.0 not verified.
- Sources: https://github.com/livekit/rust-sdks/pull/1745 , https://crates.io/api/v1/crates/livekit ,
  https://github.com/livekit/rust-sdks/blob/main/livekit/CHANGELOG.md
- Local registry has only 0.7.47 sources; the crates proxy (:3080) fetches on demand.
