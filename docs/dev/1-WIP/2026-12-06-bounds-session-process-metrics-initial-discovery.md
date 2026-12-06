# Initial Discovery: Per-session process metrics (#bounds n17)

**Changeset**: [2026-12-06-bounds-session-process-metrics.md](./2026-12-06-bounds-session-process-metrics.md)
**Date**: 2026-12-06
**Passes**: 2

> Single standalone node: plan-streak's whole-work discovery file and this companion would be the
> same content, so the passes are written here directly.

## Combined Conclusions

**Packages in play.** `tddy-metrics` (process reader), `tddy-metrics-store` (sampler source,
`daemon_store`), `tddy-session-lifecycle` (session roots adapter, beside `DaemonTerminalSessionStore`),
`tddy-daemon-kernel` (config switch), `tddy-daemon` (wiring only — its CLAUDE.md forbids logic).

**Mechanism today.** The sampler is synchronous (`SampleSource::sample`); the daemon already reaches
live host state from a sampler closure via `session_host_slot` + `block_in_place(handle.block_on)`
(`task_counts`, `build_context.rs:263-293`). The store is opened before the host exists, so a roots
closure answers empty until `install_session_host` fills the slot.

**Where a session's processes start.**
- PTY-run CLI agents (claude, cursor, opencode, muse, warp): a direct daemon child; pid on the main
  `PtyHandle` (`CliSessionManager::get`). Spawned by the daemon itself even on a supervised host.
- tmux-run agents: a child of the OS user's tmux **server**; the daemon's main `PtyHandle.pid` is the
  tmux **client**. The pane pid is in `.session.yaml` `pid` (never cleared — untrustworthy alone) and
  the pane's start in `tabs.yaml` (main tab, `tmux` node, `start`). Verifying one against the other
  (`process_start`) makes the pid trustworthy — the guard `end_tmux_run_agent` already uses.
- Tool sessions: `ProcessTab.pid` (`process_tab(id)`). Sandboxed: `runner_pid()`. Shell terminals:
  `list_terminals(id)` handles of kind `bash`.
- Remote (`target:`) sessions: the local main is ssh/coder — not the agent.
- Live set: `DaemonTerminalSessionStore::live_sessions()` (CLI ∪ sandboxes ∪ tab jails, ids only).

**Cgroups.** No session scope exists in production: the daemon never calls `CreateScope`
(`scope: None` everywhere; todo 2026-11-09). Jail scopes from `tddy-sandbox-cgroups` are
`tddy-sandbox-<seq>.scope`, not session-identifiable and not stored. → operator: walk only now.

**Platform APIs.** All in `libc` 0.2.186 (already a dependency): `proc_listchildpids`,
`proc_pidinfo(PROC_PIDTBSDINFO)`, `proc_pid_rusage(RUSAGE_INFO_V4)` (`ri_phys_footprint`,
`ri_child_*_time`, mach units). Linux: `/proc/<pid>/{stat,status,comm}`, one `/proc` ppid scan.

**Constraints.** No new external dependency. `connection_service.rs` is over budget (code issue) —
the adapter lives under `terminal_session_adapter.rs`. `config.rs` (kernel) is 1,764 lines, no record.
The read tools (#1144) need no change.

**Operator decisions (2026-12-06).** Walk only, cgroup deferred to todo 2026-11-09; footprint +
RSS with footprint primary; top 5 by footprint labelled `pid`/`ppid`/`command`; tmux root from the
session dir, start-verified; a `metrics_store.session_processes` switch covering both states.

## Exploration 1: metrics crates, libc bindings, deferred-work scan — 2026-12-06

**Agent**: parent Grep/Glob/Read
**Scope**: `tddy-metrics`, `tddy-metrics-store`, libc's Darwin bindings, cgroup scope naming,
`docs/dev/todo/`, `packages/*/docs/code-issues/`, the frozen-cursor post-mortem review (#1167)

### Sequence

1. Read `packages/tddy-metrics/src/process_stats.rs` — the existing self-process reader to extend.
2. Read `packages/tddy-metrics/Cargo.toml`, `packages/tddy-metrics-store/Cargo.toml` — what is
   already a dependency (`libc`, `sysinfo`).
3. Read `packages/tddy-metrics-store/src/{lib,sampler,sources}.rs` — the sampler and its sources.
4. Grep `pub \|fn record\|series` in `packages/tddy-metrics-store/src/store.rs` — how a series is
   keyed (name + labels).
5. Grep `fn proc_listchildpids|fn proc_pid_rusage|rusage_info_v4|ri_phys_footprint|RUSAGE_INFO_V4|
   ri_child_user_time|PROC_PIDTBSDINFO|pbi_ppid` in the libc crate source (registry 0.2.190; the
   lockfile pins 0.2.186) — whether the Darwin APIs the design names are already bound.
6. Grep `pane_pid_and_start` in `packages/` — the tmux pane root; Read
   `packages/tddy-cli-sessions/src/tmux.rs:520-560` and `process_start.rs`.
7. Grep `"tddy-session-|tddy\.slice|\.scope"` in `packages/` — cgroup scope naming.
8. Grep `scope: None|CreateScope|create_scope|daemon-creates-no-cgroup-scope` outside the
   supervisor — whether the daemon creates session scopes.
9. Step 2b: `ls packages/<pkg>/docs/code-issues/` for the candidate packages; grep `Claimed by:`.
10. Step 2b: `grep -rl -iE 'metrics|process tree|rss|footprint|cgroup|memory\.current|per-session|
    proc_pid|sampler' docs/dev/todo/`; read the bodies of the candidates.
11. Read the post-mortem review `docs/dev/todo/2026-12-06-frozen-cursor-session-postmortem-review.md`
    on branch `docs/frozen-cursor-postmortems-2026-12-06` (PR #1167, not on master yet).
12. Read `docs/ft/daemon/daemon-settings.md` § Resource history, and the two `#bounds` changelog
    entries (`2026-12-05-bounds-metrics-store.md`, `2026-12-06-bounds-metrics-tools.md`).
13. Grep `ListMetricSeries` — the read side (#1144) lives in `tddy-tool-engine/src/metrics_tools.rs`
    and `tddy-daemon-rpc/src/exec_tool/project_home/metrics.rs`.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|------|----------------|------------|--------------|
| Grep | `proc_listchildpids` … | libc 0.2.190 `src/unix/bsd/apple/mod.rs` | `:5479 proc_listchildpids`, `:5515 proc_pid_rusage`, `:1185 rusage_info_v4` (with `ri_phys_footprint`, `ri_child_user_time`), `:4248 RUSAGE_INFO_V4`, `:676 pbi_ppid`, `:3978 PROC_PIDTBSDINFO`, `:5473 proc_listallpids` |
| Grep | `pane_pid_and_start` | `packages/` | `tddy-cli-sessions/src/tmux.rs:521` (def), `tddy-agent-launch/src/tmux_agent_end.rs:38`, `cli_harness_tmux.rs:143` |
| Grep | `tddy.slice` / `.scope` | `packages/` | `tddy-supervisor/src/policy.rs:467` `tddy-{name}.scope`; `supervisor.rs:576` `/sys/fs/cgroup/tddy.slice/tddy-{name}.scope`; `tddy-sandbox-cgroups/src/lib.rs:553` `tddy-{session_name}-{seq}.scope` (jail scopes) |
| Grep | `scope: None` / `CreateScope` | `packages/` minus supervisor | `tddy-spawn/src/supervisor_spawn.rs:71,418` `scope: None`; `tddy-session-lifecycle/src/coding_agent_launcher.rs:357` `TODO(daemon-creates-no-cgroup-scope-for-supervised-spawns)`; no `CreateScope` caller |
| Grep | `Claimed by:` | code-issues of the candidate packages | none |

### Inspected files

#### `packages/tddy-metrics/src/process_stats.rs`

**Why**: the reader this node generalises from "this process" to "any pid".
**Excerpt**:

```rust
pub struct ProcessSnapshot { pub resident_bytes: u64, pub open_fds: u64, pub threads: u64, pub cpu_seconds: f64 }
pub struct ProcessStats;
impl ProcessStats { pub fn sample() -> std::io::Result<ProcessSnapshot> { platform::sample() } }
// linux: /proc/self/statm (resident pages), /proc/self/status (Threads:), /proc/self/stat (utime 14 + stime 15)
// macos: proc_pidinfo(getpid(), PROC_PIDTASKINFO) → pti_resident_size, pti_total_user + pti_total_system
//        (mach absolute units × mach_timebase_info ratio → ns), /dev/fd count
```

Self-only (`/proc/self`, `getpid()`); no footprint, no child times, no ppid.

#### `packages/tddy-metrics-store/src/sampler.rs` / `sources.rs`

**Why**: where a new source plugs in.
**Excerpt**:

```rust
pub trait SampleSource: Send + Sync { fn name(&self) -> &'static str; fn sample(&self) -> Result<Vec<Sample>, String>; }
// MetricsSampler::tick: each source's samples appended; a failing source is logged and skipped
pub fn daemon_store(fs, data_dir, config, limits, tasks: TaskCounts, now) -> Result<(Arc<MetricsStore>, MetricsSampler), StoreError>
// sources: ProcessSource, TaskSource(tasks), DiskSource, LimitsSource
```

`TaskCounts = Arc<dyn Fn() -> Vec<(String, u64)> + Send + Sync>` is the precedent for handing the
store a daemon-side view as a closure, so the store crate does not depend on the daemon's crates.
`tddy-metrics-store` already depends on `sysinfo 0.33` (used by `DiskSource`).

#### `packages/tddy-metrics-store/src/store.rs`

A series is `(name, labels)`; `record` inserts a `series` row on first sight per day file, then a
`samples` row. Labels are a `BTreeMap<String, String>`. So every distinct label set is a series:
top-N process series labelled by pid create one series per process that ever makes the top N.

#### `packages/tddy-cli-sessions/src/tmux.rs:521`

```rust
pub fn pane_pid_and_start(os_user: &str, name: &str) -> Result<(u32, ProcessStart), TmuxError>
```

Runs `tmux` as `os_user` (a subprocess per call) — the sampler should not call it per tick; the pane
pid is learned once at start (`cli_harness_tmux.rs:143`) and should be carried, not re-read.

#### `docs/dev/todo/2026-11-09-daemon-creates-no-cgroup-scope-for-supervised-spawns.md`

**Why**: the cgroup path's precondition.
**Finding**: on a supervised host **no session scope exists today**. The supervisor can place a
spawn in a named scope (`tddy.slice/tddy-<name>.scope`, created by `CreateScope`), but the daemon
never calls `CreateScope` and passes `scope: None` on every spawn (`tddy-spawn/src/supervisor_spawn.rs:71,418`;
`coding_agent_launcher.rs:357` carries the `TODO`). Verified in the tree on 2026-12-06.

#### Post-mortem review (PR #1167, `2026-12-06-frozen-cursor-session-postmortem-review.md`)

R2 "Child RSS monitoring and cap" — **"Right; P0, but measure `phys_footprint`, not RSS"**: 43003 had
RSS 273 MB vs footprint 354 MB + 90 MB compressed. Use
`proc_pid_rusage(RUSAGE_INFO_V4).ri_phys_footprint`, record it per session in the metrics store
"which today has only daemon-self series", and add a liveness signal (a stuck process can sit at a
low footprint). Activity Monitor's Memory column **is** `phys_footprint`. The cap and the stall
watchdog (R5) and pre-kill forensics (M1) are separate recommendations.

### Findings

- `libc` (already a `tddy-metrics` dependency) binds every Darwin call the design names:
  `proc_listchildpids`, `proc_pidinfo(PROC_PIDTASKINFO | PROC_PIDTBSDINFO)`, `proc_pid_rusage` with
  `rusage_info_v4` (`ri_phys_footprint`, `ri_child_user_time`, `ri_child_system_time`,
  `ri_resident_size`). **No new dependency.**
- The cgroup path has nothing to read in production until the scope todo closes. The reader can be
  built and tested against a fixture directory, and the per-session choice of source must come from
  a recorded fact (the session's scope), never from "try cgroup, else walk".
- The read side (#1144) needs no change: new series appear in `ListMetricSeries` automatically, and
  `QueryMetric` takes exact labels.
- Code-issues: `tddy-metrics` and `tddy-metrics-store` have **no** `docs/code-issues/` directory
  (never analyzed). No claimed issue in any candidate package.

## Exploration 2: where the daemon knows each live session's processes and scopes — 2026-12-06

**Agent**: Explore subagent (very thorough), 63 steps
**Scope**: session pid registries, tmux pane facts, cgroup scope creation, supervisor detection,
in-process live-session APIs, `build_context.rs` around `daemon_store`

### Sequence (condensed from the agent's 63 steps)

1. Grep `registered`+`pid`, `daemon_store`, `spawn_tool` — the log line, the store call site.
2. Read `tddy-daemon/src/runtime/build_context.rs`, `tasks.rs`, `mount_host.rs:386-446`,
   `integrations.rs:15-84`, `runtime.rs:48-140`, `main.rs:41-66`, `tddy-daemon/CLAUDE.md`.
3. Read `tddy-cli-sessions/src/cli_session_manager.rs`, `cli_session_manager/{pty_spawn,pty_handle,
   terminals,process_tab,tmux_reattach,tmux_main,tmux_terminal}.rs`, `tmux.rs:200-559`.
4. Read `tddy-daemon-kernel/src/live_sessions.rs`; `tddy-task/src/task.rs:100-190`;
   `tddy-pty/src/runtime.rs:45-135`.
5. Read `tddy-agent-launch/src/{cli_harness_tmux,tmux_agent_end,claude_cli_tmux,tool_session_spawn,
   tool_process_tab,svc_signal_session,tmux_main_roster}.rs`, `opencode_cli_spawn/harness_launch.rs`.
6. Read `tddy-changeset/src/{session_metadata,tab_roster}.rs`; `svc_reattach_live_tmux_tabs.rs`;
   `terminal_session_adapter.rs`; `handler_state.rs:270-310`; `svc_terminal_ports.rs:40-70`.
7. Read `tddy-supervisor/src/{cgroup_broker,policy,request,supervisor,server,client}.rs` and
   `supervisor/session_table.rs:268-287`; grep `create_scope|CreateScope|scope_procs|attach_pid`.
8. Read `tddy-spawn/src/{supervisor_spawn,supervisor_client}.rs`; `coding_agent_launcher.rs:349-367`;
   `coding_agent_relay.rs:60-110`.
9. Read `tddy-sandbox-cgroups/src/lib.rs:85-250,530-735`; `tddy-sandbox/src/spec.rs:78-83`;
   `tddy-daemon-sandbox/src/{sandbox_session,runner_spawn,tab_jails}.rs`.
10. Read `docs/ft/daemon/systemd-install.md`, `tddy-supervisor/docs/architecture.md:245-289`.

### Inspected files (load-bearing excerpts)

```rust
// tddy-daemon/src/runtime/build_context.rs:211-237 — open_metrics_store
let tasks = task_counts(self);
match tddy_metrics_store::daemon_store(Arc::new(tddy_fs::DiskFs), &self.identity.keys.tddy_data_dir,
    StoreConfig { retention_days: … }, tddy_limits::LimitRegistry::process(), tasks, SystemTime::now()) {
    Ok((store, sampler)) => { self.tasks.metrics_sampler = Some((sampler, interval)); self.metrics_store = Some(store); }
    Err(error) => log::error!(…),
}
// task_counts (l.263-293): slot.get() → host.task_registry() → Handle::try_current()
//   → tokio::task::block_in_place(|| handle.block_on(registry.list()))
// mount_host.rs:412: self.session_host_slot.set(Arc::clone(&connection_arc));
```

```rust
// tddy-cli-sessions/src/cli_session_manager/pty_spawn.rs:452-460
log::info!(target: "tddy_daemon::claude_cli_session",
    "spawn_tool: registered session={} terminal={} kind={} pid={} task_id={}", …);
// pty_handle.rs: pub struct PtyHandle { terminal_id, kind, worktree_path, model, tmux_session: Option<String>, pub pid: u32, task_id }
// terminals.rs:145-168: live_agent_sessions() = mains/agent terminals ∪ detached watchers ∪ process tabs
// process_tab.rs:37-41: pub struct ProcessTab { pub terminal_id: String, pub kind: String, pub pid: u32 }
```

```rust
// tddy-agent-launch/src/claude_cli_tmux.rs:17-24
pub struct TmuxLaunched { pub handle: Arc<PtyHandle> /* tmux client */, pub pane_pid: u32, pub tmux_session: String }
// cli_harness_tmux.rs:117-169 attach_and_record_main: pane_pid_and_start → record_tmux_main(…, start)
// svc_signal_session.rs:9-21 held_agent_pid: cli.get(id).pid (the tmux CLIENT for tmux mains) else sandbox.runner_pid()
```

```rust
// tddy-changeset/src/session_metadata.rs: pub pid: Option<u32>; pub tmux_session: Option<String>
//   "For a tmux-run session `pid` is the pane's process, not the tmux client's." No os_user field.
// tddy-daemon-kernel/src/live_sessions.rs: "The pid a session's `.session.yaml` records is never
//   consulted: nothing clears it when the agent exits, and once the OS reissues it … kill(pid, 0)
//   reads a dead session as running."
// tab_roster.rs:146-151 LaunchNode::tmux(session, os_user); START_PROPERTY = "start" (epoch secs)
```

```rust
// tddy-supervisor/src/policy.rs:455-468 scope_dir(base, name) → base.join(format!("tddy-{name}.scope"))
// tddy-spawn/src/supervisor_spawn.rs:65-72, 418: scope: None
// coding_agent_launcher.rs:357: start_relayed(relay, …, None) // TODO(daemon-creates-no-cgroup-scope-for-supervised-spawns)
// tddy-sandbox-cgroups/src/lib.rs:552-553 scope_dir_in → tddy-{session_name}-{seq}.scope;
//   session_name_from(spec) = file name of project_root = "sandbox" for session jails; path not stored
// tddy-spawn/src/supervisor_client.rs:19-38 SpawnBackendChoice::{Supervisor{socket_path}, ForkedWorker} from TDDY_SUPERVISOR_SOCKET
```

### Grep / glob

| Pattern | Notable hits |
|---|---|
| `registered` & `pid` | `pty_spawn.rs:454` |
| `daemon_store` | `sampler.rs:67`, `build_context.rs:217`, `tests/sampler_acceptance.rs:90,124` |
| `live_agent_sessions` | `terminals.rs:17,145` |
| `pane_pid` | `claude_cli_tmux.rs:22`, `cli_harness_tmux.rs:69,99,239,264`, `harness_launch.rs:261`, `svc_signal_delete_session.rs:520` |
| `create_scope\|CreateScope` (non-test, outside supervisor) | none |
| `scope: None` | `supervisor_spawn.rs:71,418` |
| `session_host_slot` | `build_context.rs:72,148,266`, `mount_host.rs:412` |
| `impl.*HeldSessions for` | `terminals.rs:16`, `terminal_session_adapter.rs:181` |

### Findings

1. **Agent pids.** CLI agents are always daemon-spawned (PTY child or tmux pane), never through the
   supervisor (`systemd-install.md:47`). Registries: `CliSessionManager` (terminals, process tabs,
   task registry with `pid_slot`), `SandboxSessionManager::runner_pid()`. No public "all sessions with
   pids" iterator — `live_agent_sessions()` gives ids; per id, `get`/`process_tab`/`list_terminals`.
2. **tmux.** Name derivable (`agent_tmux_session_name(id)` = `tddy-<id>`); os_user and start in
   `tabs.yaml`; pane pid in `.session.yaml`. `pane_pid*` spawn tmux and block — not for a per-tick
   path. Detached tmux agents are live (watchers) but have no terminal entry.
3. **Cgroups.** Supervisor scopes are never created by the daemon; jail scopes are anonymous and not
   stored. Supervised detection: `SpawnBackendChoice` from `TDDY_SUPERVISOR_SOCKET`
   (`BuildContext.options.spawn_backend`); `RuntimeHost::Embedded` = Desktop.
4. **In-process APIs.** `DaemonSessionHost::terminal_sessions() -> DaemonTerminalSessionStore` and
   `tddy_data_dir()` (`handler_state.rs:57`) are public; `DaemonTerminalSessionStore` holds the CLI
   manager, sandboxes and tab jails (private fields; a child module can reach them).
5. **`build_context.rs`.** See the excerpt; the sampler is spawned in `RuntimeTasks::spawn`
   (`tasks.rs:279-282`). The closure answers empty until the host is installed.
6. **Discrepancy noted:** `held_agent_pid` signals the tmux client, not the agent, for tmux mains —
   not this PR's to fix (signal path out of scope); worth a todo at wrap if not already recorded.
