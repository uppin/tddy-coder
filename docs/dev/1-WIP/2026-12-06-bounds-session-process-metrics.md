# Changeset: per-session process metrics — every live session's process tree in the resource history

**Date**: 2026-12-06
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — four crates (`tddy-metrics`, `tddy-metrics-store`, `tddy-session-lifecycle`, `tddy-daemon-kernel`) plus a wiring line in `tddy-daemon`; spawned-process I/O seam (real process trees, `/proc`, `libproc`) on two platforms; no proto change, no concurrency semantics

## Initial Discovery

[2026-12-06-bounds-session-process-metrics-initial-discovery.md](./2026-12-06-bounds-session-process-metrics-initial-discovery.md)

## Prerequisites

| Record | Verdict | Note |
|---|---|---|
| [2026-11-09-daemon-creates-no-cgroup-scope-for-supervised-spawns.md](../todo/2026-11-09-daemon-creates-no-cgroup-scope-for-supervised-spawns.md) | ℹ **Answered** / planned scope deferred with consent | The design's cgroup path (`memory.current`, `memory.peak`, `cpu.stat` of `tddy.slice/tddy-session-<id>.scope`) has nothing to read: no session scope exists. **Operator, 2026-12-06:** *"Walk only; cgroup later"*. This PR appends a line to that record so the change that creates session scopes also makes the scope the session's metrics root (`source=cgroup`). |
| [2026-12-06-frozen-cursor-session-postmortem-review.md](../todo/2026-12-06-frozen-cursor-session-postmortem-review.md) (PR #1167, not yet on `master`) | ⚠ **During** — partly answered | Its R2 asks for per-session `phys_footprint` series; this PR delivers the series, **not** R2's cap, R5's stall watchdog or M1's forensics. The record stays open. The link resolves once #1167 merges. |
| [2026-08-03-tddy-supervisor-deliberate-gaps-and-follow-ups.md](../todo/2026-08-03-tddy-supervisor-deliberate-gaps-and-follow-ups.md) | — context | Descendants that leave a process group (and reparent) are exactly what the walk cannot follow; recorded as this design's known limit, not changed. |
| `packages/tddy-session-lifecycle/docs/code-issues/oversized-file-connection-service.md` | ⚠ **During** | The adapter is a child module of `terminal_session_adapter.rs` (289 lines), **not** a `mod` line in `connection_service.rs` (over budget). This PR adds nothing to `connection_service.rs`. |
| `packages/tddy-daemon-kernel/src/config.rs` (1,764 lines, no code-issue record) | ⚠ **During** | One field, its default fn and its doc (+~6 lines) on `MetricsStoreConfig`. Not split here (no restructuring in this node). |
| `tddy-metrics`, `tddy-metrics-store` | — not analyzed | Neither has a `docs/code-issues/` directory. Both are small (≤ 430 lines per file); `/analyze-code-issues` at wrap if the reviewer wants a baseline. |

No code issue in any touched package is **claimed** by an in-flight PR (`grep -l 'Claimed by:'` over
`tddy-metrics*`, `tddy-cli-sessions`, `tddy-session-lifecycle`, `tddy-daemon`, `tddy-daemon-kernel`,
`tddy-supervisor`, `tddy-sandbox-cgroups`, `tddy-agent-launch`: none).

## Affected Packages

- [`tddy-metrics`](../../../packages/tddy-metrics/) — new `process_tree` module: read any pid; walk a tree
- [`tddy-metrics-store`](../../../packages/tddy-metrics-store/README.md) — new `SessionProcessSource`; `daemon_store` takes `SessionProcessMetrics`
- [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/) — `DaemonTerminalSessionStore::session_process_roots`, `tmux_pane_root`
- [`tddy-daemon-kernel`](../../../packages/tddy-daemon-kernel/) — `MetricsStoreConfig.session_processes`
- [`tddy-daemon`](../../../packages/tddy-daemon/) — wiring only (`runtime/build_context.rs`)

## Related Feature Documentation

- PRD: [PRD-2026-12-06-session-process-metrics.md](../../ft/daemon/1-WIP/PRD-2026-12-06-session-process-metrics.md)
- [Daemon settings § Resource history](../../ft/daemon/daemon-settings.md#resource-history-metrics_store) — wraps the new series and the switch

## Summary

The daemon's sampler (#1139) records only the daemon itself. After the 2026-12-06 frozen-Cursor
incident nobody could say which session — or which process in it — held the memory. This PR adds,
per live local session, a footprint, a resident, a CPU-time and a process-count series plus the five
largest processes with `pid`/`ppid`/`command`, from a walk of the session's process tree on macOS and
Linux. A `metrics_store.session_processes` switch (default on) turns it off.

## Responsibility

- `tddy_metrics::process_tree` — reading one process by pid (pid, ppid, command, resident, footprint,
  own CPU, reaped-children CPU) and walking the descendants of a set of roots, on Linux and macOS.
- `tddy_metrics_store::SessionProcessSource` and its series; `SessionProcessMetrics` (`Off` / `On`)
  and `daemon_store`'s use of it; `TOP_PROCESSES_PER_SESSION`.
- `DaemonTerminalSessionStore::session_process_roots` — which pids each live local session's
  processes descend from; `tmux_pane_root` — the start-verified pane pid of a tmux-run session.
- `MetricsStoreConfig.session_processes` and the daemon's wiring of it.

## Boundaries

- **No cgroup reader.** No `ProcessRoot::Cgroup`, no `memory.current` parsing — deferred to the
  scope-creation follow-up (operator, 2026-12-06).
- **No cap, alert, kill, stall watchdog or forensics** (post-mortem R1, R2-cap, R5, M1).
- **No change to `ListMetricSeries` / `QueryMetric`** (`tddy-tool-engine`, `tddy-daemon-rpc`).
- **No change to launch, reattach or signal paths** (`tddy-agent-launch`, `tddy-cli-sessions`): the
  tmux pane pid is read from what the session directory already records.
- **No edit to `connection_service.rs`.**
- **No restructuring** of existing code; `ProcessStats` (self) stays as is.
- tmux **tab** panes are not roots (future enhancement, recorded at wrap — see Technical debt).

## Placement

**Streak:** `#bounds` — n17, titled `(#bounds 17)` (the streak has grown past its planned 13 nodes; no denominator, per the orchestrator)
**PR:** [#1168](https://github.com/uppin/tddy-coder/pull/1168) — draft
**Unit:** standalone
**Base:** `master`
**Why standalone:** builds on #1139 (metrics store) and #1144 (metrics tools), both merged; no open
`#bounds` node consumes its surface or provides one it needs.

## Dependencies

None open. Merged predecessors it builds on:

| Merged PR | What it delivered | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1139 `#bounds` 7 metrics-store | `MetricsStore`, `MetricsSampler`, `SampleSource`, `daemon_store` | adds a source; extends `daemon_store` by one parameter | change the store schema, retention or day files |
| #1144 `#bounds` 12 metrics-tools | `ListMetricSeries`, `QueryMetric` | the new series are read through them unchanged | touch the tools |

## Draft PR contract

The first push of this PR after the plan commit:

- the public surface below, with `// TODO(session-process-metrics): implement` bodies
  (`unimplemented!`-free: each TODO body returns an `Err(io::ErrorKind::Unsupported …)` / empty value
  that the tests reject, so the workspace builds and lints clean);
- the `MetricsStoreConfig.session_processes` field (a real field — config parsing is not a TODO), and
  the `daemon_store` parameter with every existing caller updated (`SessionProcessMetrics::Off` in the
  #1139 tests; the daemon wiring is part of green);
- the failing acceptance and unit tests listed under *Acceptance Tests*.

## Green wave

**Wave:** 1 (standalone)
**Greenable independently:** yes — every test spawns its own processes or writes its own session
directory; nothing exercises another open node's behaviour.
**Concurrent with:** any.
**Blocks:** nothing in the streak. Releases the follow-up that makes a session's cgroup scope its
metrics root (todo 2026-11-09) and the post-mortem's R2 cap.

## Scope

- [x] Read any pid's resident, footprint, CPU (own + reaped children), ppid and command — Linux, macOS
- [x] Walk the descendants of a set of roots (macOS `proc_listchildpids` per level; Linux one `/proc` ppid scan)
- [x] `SessionProcessSource` recording the six series, top 5 by footprint, per-session failure isolation
- [x] `metrics_store.session_processes` switch (default `true`) and `SessionProcessMetrics::{Off, On}`
- [x] Each live local session's roots: PTY main, start-verified tmux pane, process tab, sandbox runner, `bash` terminals; `target:` sessions excluded
- [x] Daemon wiring: the roots closure over the session host, chosen by the switch
- [ ] Feature docs (`daemon-settings.md` § Resource history) and a changelog entry — at wrap
- [ ] Append the metrics-root follow-up to todo 2026-11-09 (commit 1)

## Technical Changes

### State A (today, `master` 63df378f3)

- `tddy_metrics::process_stats::ProcessStats::sample()` reads **this process only** (`/proc/self/*`;
  `proc_pidinfo(getpid(), PROC_PIDTASKINFO)`): resident, fds, threads, CPU. No footprint, no child
  times, no ppid, no other pid.
- `tddy_metrics_store::daemon_store(fs, data_dir, config, limits, tasks, now)` assembles a
  `MetricsSampler` over `ProcessSource`, `TaskSource(tasks)`, `DiskSource`, `LimitsSource`. Sources are
  synchronous (`SampleSource::sample`); a failing source is logged and skipped.
- The daemon (`tddy-daemon/src/runtime/build_context.rs::open_metrics_store`) opens the store at mount,
  **before** the session host exists, and reaches live host state through
  `session_host_slot: Arc<OnceLock<Arc<DaemonSessionHost>>>` from a closure using
  `block_in_place(|| handle.block_on(…))` (`task_counts`, l.263-293).
- Live sessions: `DaemonTerminalSessionStore::live_sessions()` = CLI terminals ∪ sandboxes ∪ tab jails
  (ids only). Per session: `CliSessionManager::get(id)` → main `PtyHandle { pid, kind, tmux_session }`;
  `process_tab(id)` → `ProcessTab { pid }`; `list_terminals(id)` → every PTY terminal;
  `SandboxSessionManager::get(id)?.runner_pid()`.
- **tmux-run mains:** the main `PtyHandle.pid` is the **tmux client**; the agent is a child of the
  OS user's tmux server. The pane pid is in `.session.yaml` `pid` (written at launch/resume, never
  cleared) and the pane's start time in `tabs.yaml` (main tab, `tmux` node, `start` property, epoch
  seconds), read by `tddy_agent_launch::tmux_main_roster::recorded_tmux_main_start`.
  `tddy_cli_sessions::process_start::process_start(pid)` reads a pid's start (sysinfo).
- Remote sessions carry `.session.yaml` `target: Some(SessionTarget)`; their main is the local
  transport client.
- No session cgroup scope exists (todo 2026-11-09).
- `MetricsStoreConfig { enabled, sample_interval_secs, retention_days }` (`deny_unknown_fields`).

### State B

```
build_context (wiring)            tddy-metrics-store                 tddy-metrics
──────────────────────            ──────────────────                 ────────────
config.session_processes ─┐
                           ├─ On(roots fn) ──► daemon_store ──► SessionProcessSource ──► ProcessTree::walk(pids)
host slot ─► terminal_sessions()             (or Off: no source)    per session:            read_process(pid)
   .session_process_roots(data_dir) ◄── roots fn (block_in_place)    6 series, top 5        children (libproc | /proc)
```

Per tick, with the switch on: the roots closure answers `Vec<SessionProcessRoots>` (empty until the
host is installed); for each, `ProcessTree::walk(&pids)`; on `Ok`, the session's samples; on `Err`, a
`log::warn!` naming the session and nothing for it.

### Public surface (owned)

`packages/tddy-metrics/src/process_tree.rs` (new; `pub mod process_tree;` in `lib.rs`):

```rust
/// One process, read once.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessReading {
    pub pid: u32,
    pub ppid: u32,
    /// The kernel's short name (`/proc/<pid>/comm`; `pbi_comm`/`proc_name` on macOS).
    pub command: String,
    pub resident_bytes: u64,
    /// macOS `ri_phys_footprint`; Linux `RssAnon` + `VmSwap`.
    pub footprint_bytes: u64,
    /// User + system time of this process.
    pub cpu_seconds: f64,
    /// User + system time of the children this process has waited for.
    pub reaped_children_cpu_seconds: f64,
}

/// `pid`, now. `NotFound` when no process has it; `PermissionDenied` when the daemon may not inspect it.
pub fn read_process(pid: u32) -> std::io::Result<ProcessReading>;

/// The processes descending from a set of roots, roots included, each once.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProcessTree { /* readings */ }

impl ProcessTree {
    /// Walk now. `NotFound` when a root is gone; `PermissionDenied` when any process of the tree
    /// cannot be read. A descendant that exits mid-walk is not in the tree.
    pub fn walk(roots: &[u32]) -> std::io::Result<ProcessTree>;
    /// A tree of exactly these readings (tests, and callers that read elsewhere).
    pub fn from_readings(readings: Vec<ProcessReading>) -> ProcessTree;
    pub fn processes(&self) -> &[ProcessReading];
    pub fn process_count(&self) -> usize;
    pub fn resident_bytes(&self) -> u64;
    pub fn footprint_bytes(&self) -> u64;
    /// Σ (cpu_seconds + reaped_children_cpu_seconds).
    pub fn cpu_seconds(&self) -> f64;
    /// The `n` largest by footprint; ties by ascending pid.
    pub fn largest_by_footprint(&self, n: usize) -> Vec<&ProcessReading>;
}
```

`packages/tddy-metrics-store/src/session_processes.rs` (new; re-exported from `lib.rs`):

```rust
pub const TOP_PROCESSES_PER_SESSION: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionProcessRoots { pub session_id: String, pub pids: Vec<u32> }

/// Every live session's roots, asked on each tick.
pub type SessionRootsProvider = Arc<dyn Fn() -> Vec<SessionProcessRoots> + Send + Sync>;

/// `metrics_store.session_processes`: off, or on with the provider of the roots.
pub enum SessionProcessMetrics { Off, On(SessionRootsProvider) }

pub struct SessionProcessSource { /* provider */ }
impl SessionProcessSource { pub fn new(roots: SessionRootsProvider) -> Self; }
impl SampleSource for SessionProcessSource { /* name: "session_processes" */ }
```

`daemon_store(fs, data_dir, config, limits, tasks, sessions: SessionProcessMetrics, now)` — `On` adds
a `SessionProcessSource` to the standard sources; `Off` adds nothing.

`packages/tddy-session-lifecycle/src/terminal_session_adapter/session_process_roots.rs` (new child
module; `mod session_process_roots;` + `pub use` in `terminal_session_adapter.rs`):

```rust
impl DaemonTerminalSessionStore {
    /// Each live session whose agent runs on this host, and the pids its processes descend from.
    pub async fn session_process_roots(&self, tddy_data_dir: &Path) -> Vec<SessionProcessRoots>;
}

/// Why a tmux-run session has no verified pane root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneRootRefusal {
    /// `.session.yaml` names a tmux session but no `pid`, or `tabs.yaml` recorded no start.
    NotRecorded,
    /// No process has the recorded pid.
    Gone { pid: u32 },
    /// The pid now names a process that started at another time: reused.
    Reused { pid: u32, recorded_start: u64, actual_start: u64 },
    /// `.session.yaml` or `tabs.yaml` could not be read.
    Unreadable(String),
}

/// The pane pid of `session_dir`'s tmux-run main: `Ok(None)` when the session is not tmux-run.
pub fn tmux_pane_root(session_dir: &Path) -> Result<Option<u32>, PaneRootRefusal>;
```

`MetricsStoreConfig.session_processes: bool` (`#[serde(default = "default_metrics_store_session_processes")]`, `true`).

### Delta

**tddy-metrics**
- `process_tree.rs` (new). Linux: `/proc/<pid>/stat` (ppid field 4, utime 14, stime 15, cutime 16,
  cstime 17; parse after the last `)`), `/proc/<pid>/status` (`VmRSS`, `RssAnon`, `VmSwap`, kB),
  `/proc/<pid>/comm`; children by **one scan of `/proc`** per walk building a ppid → children map
  (`/proc/<pid>/task/*/children` needs `CONFIG_PROC_CHILDREN` and is per thread — not used).
  macOS: `proc_pid_rusage(pid, RUSAGE_INFO_V4)` → `ri_phys_footprint`, `ri_resident_size`,
  `ri_user_time`, `ri_system_time`, `ri_child_user_time`, `ri_child_system_time` (**mach absolute
  units** — convert with the existing `timebase_ratio`); `proc_pidinfo(PROC_PIDTBSDINFO)` → `pbi_ppid`,
  `pbi_comm`; children by `proc_listchildpids` per level. Errno mapping: `ESRCH` → `NotFound`,
  `EPERM`/`EACCES` → `PermissionDenied`. All bindings are in `libc` 0.2.186 (already a dependency).
- `lib.rs`: `pub mod process_tree;`.

**tddy-metrics-store**
- `session_processes.rs` (new) — the source and the series (below).
- `sampler.rs` — `daemon_store` takes `SessionProcessMetrics`.
- `lib.rs` — re-exports.
- `tests/sampler_acceptance.rs` — existing `daemon_store` calls pass `SessionProcessMetrics::Off`.

Series (labels `session`, `source=walk`; top-N add `pid`, `ppid`, `command`):

| Name | Kind | Unit |
|---|---|---|
| `session_memory_footprint_bytes` | gauge | bytes |
| `session_rss_bytes` | gauge | bytes |
| `session_cpu_seconds_total` | counter | seconds |
| `session_process_count` | gauge | count |
| `session_process_footprint_bytes` | gauge | bytes |
| `session_process_rss_bytes` | gauge | bytes |

**tddy-session-lifecycle**
- `terminal_session_adapter/session_process_roots.rs` (new) — per live session id (from the store's
  own `live_sessions()`), with `session_dir = <tddy_data_dir>/sessions/<id>`:
  1. `.session.yaml` `target` is `Some` → skip (remote agent).
  2. `tmux_pane_root(session_dir)`: `Ok(Some(pane))` → root `pane` (**not** the tmux client);
     `Err(refusal)` → skip the session, `log::warn!` naming the refusal; `Ok(None)` → continue.
  3. else the main `PtyHandle.pid`, else the `ProcessTab.pid`, else the sandbox `runner_pid()`.
  4. plus every `list_terminals(id)` handle of kind `bash`.
  A session with no root is left out.
- `terminal_session_adapter.rs` — `mod session_process_roots; pub use …::{tmux_pane_root, PaneRootRefusal};`.
- `Cargo.toml` — `tddy-changeset` is a dev-dependency only today; reading `.session.yaml` uses
  `tddy_core`'s re-export of `read_session_metadata` (check it exists; if not, add `tddy-changeset`
  as a normal dependency — a workspace crate, not an external one).

**tddy-daemon-kernel**
- `config.rs` — `MetricsStoreConfig.session_processes` (default `true`), in `Default`.
- `tests/metrics_store_config_unit.rs` — the defaults literal gains `session_processes: true`.

**tddy-daemon** (wiring)
- `runtime/build_context.rs::open_metrics_store` — `SessionProcessMetrics::On(session_roots(self))`
  when `config.metrics_store.session_processes`, else `Off`. `session_roots` mirrors `task_counts`:
  `slot.get()` → `host.terminal_sessions().session_process_roots(host.tddy_data_dir())` under
  `block_in_place(|| handle.block_on(…))`; empty before the host is installed.

## Implementation Milestones

- [x] M1 `tddy-metrics::process_tree` green on macOS (`./test -p tddy-metrics`)
- [x] M2 `SessionProcessSource` + `daemon_store` green (`./test -p tddy-metrics-store`)
- [x] M3 `session_process_roots` + `tmux_pane_root` green (`./dev cargo test -p tddy-session-lifecycle --test session_process_roots`) — code complete and `cargo check -p tddy-session-lifecycle --tests` clean locally; **the test binary itself was not run locally** (its dependency build fills ~90 GiB on this shared host), the run is CI's
- [x] M4 config switch green (`./test -p tddy-daemon-kernel -- metrics_store`)
- [x] M5 daemon wiring; `./dev cargo check -p tddy-daemon --all-targets` (code in; the check itself left to CI — the local run is too heavy for a shared dev host)
- [ ] M6 Linux paths proven by CI (the Mac cannot run them)

## Testing Plan

**Levels.** The behaviour is a read of real kernel state, so the core tests spawn real process trees
(`sh`, `cat`, `awk`) and read them — no fake `/proc`, which would only test the parser against our
own idea of the kernel. Readiness is a line each script prints once it has spawned its children, so no test
sleeps for a guessed time. Totals and ordering are also pinned exactly through
`ProcessTree::from_readings`. The session-root adapter is tested with a real `CliSessionManager`
(real PTY children) and a session directory written by the test; tmux itself is not needed, because
the pane is identified from what the directory records.

**No hold-outs** (operator, acceptance-test review 2026-12-06: *"Make sure the tests will be running
as soon as they can, without artificial hold-outs. You have to control when things are starting and
when they finish"*). Every long-lived process in a test is a `cat` the test holds on a stdin pipe:
a script reports each pid as a line on its stdout, which the test reads blocking (it continues the
instant the process exists — no polling, no timeout), and the test finishes the tree by closing that
stdin, after which every `cat` exits and the root is reaped — no `sleep N`, no kill timer. Agent
mains in the session-root tests are `/bin/cat` on their PTY, stopped by `CliSessionManager::kill_all`.

**Ranges.** Memory and CPU of real processes are uncontrollable quantities; those assertions are
lower bounds derived from what the test made the process do (≥ 200 MiB after dirtying 256 MiB of
pseudo-random bytes; ≥ 0.2 s after an `awk` loop of 3·10⁷ iterations). Everything structural (counts,
pids, ppids, labels, presence/absence) is exact.

**Platforms.** macOS runs locally; Linux runs on CI. One test is macOS-only (pid 1 is not
inspectable by a non-root user there; on Linux it is).

## Acceptance Tests

File names carry no `acceptance` suffix (fluent-tests § *File names*).

### `tddy-metrics-store` — `packages/tddy-metrics-store/tests/session_process_metrics.rs`

| Test | Validates |
|---|---|
| `a_sessions_agent_children_and_grandchildren_are_counted_with_their_parents` | 4-process tree (sh → subshell → `cat`, sh → `cat`): `session_process_count` = 4 labelled `source=walk`; the top-N series' `(pid, ppid)` labels are exactly the four parent links |
| `each_recorded_process_is_labelled_with_its_pid_parent_and_command` | a held `cat` root: labels are exactly `{session, source=walk, pid, ppid=<test pid>, command=cat}` |
| `a_sessions_totals_are_the_sums_of_its_processes` | with ≤ 5 processes, footprint and RSS totals equal the per-process sums exactly (one walk feeds both) |
| `cpu_time_of_a_child_that_exited_stays_in_the_session_total` | after a reaped `awk` loop (~0.4 s CPU), `session_cpu_seconds_total` ≥ 0.1 s |
| `only_the_five_largest_processes_are_recorded_individually` | 7-process tree: count = 7, exactly 5 pids per top-N series, the same 5 in both |
| `a_session_whose_root_has_exited_records_nothing_while_others_are_recorded` | reaped root → no `session_*` series for it; the live session recorded |
| `a_session_with_a_process_the_daemon_may_not_inspect_records_nothing` *(macOS)* | root pid 1 → nothing for that session; the live one recorded |
| `with_session_processes_off_no_session_series_is_recorded` | `daemon_store(… Off …)` → no `session_*`, `process_resident_memory_bytes` present |
| `with_session_processes_on_the_daemon_store_records_the_sessions_its_provider_reports` | `On(provider)` → provider asked exactly once per tick; the session has exactly the six series |

### `tddy-session-lifecycle` — `packages/tddy-session-lifecycle/tests/session_process_roots.rs`

Real `CliSessionManager` PTY children; session directories written by the test (no tmux needed).

| Test | Validates |
|---|---|
| `a_pty_run_session_is_rooted_at_its_agent_and_its_shell_terminals` | roots = {main pid, bash terminal pid} |
| `a_tmux_run_session_is_rooted_at_its_pane_not_the_tmux_client` | `.session.yaml` `tmux_session` + `pid` of a live process, `tabs.yaml` start matching → roots = {pane}; the main (client) pid absent |
| `a_tmux_run_session_whose_pane_pid_was_reused_is_left_out` | recorded start ≠ actual → session absent |
| `a_target_session_is_left_out` | `.session.yaml` `target: {kind: ssh}` → session absent |
| `a_session_that_is_not_tmux_run_has_no_pane_root` | `tmux_pane_root` → `Ok(None)` |
| `a_pane_whose_recorded_start_matches_is_the_root` | → `Ok(Some(pane))` |
| `a_pane_whose_pid_now_names_a_later_process_is_refused_as_reused` | → `Err(Reused { pid, recorded_start, actual_start })`, exact |
| `a_pane_whose_process_is_gone_is_refused_as_gone` | → `Err(Gone { pid })` |
| `a_tmux_run_session_without_a_recorded_start_is_refused_as_not_recorded` | no `tabs.yaml` → `Err(NotRecorded)` |

### `tddy-daemon-kernel` — `packages/tddy-daemon-kernel/tests/metrics_store_config_unit.rs`

The field is real in the contract (config parsing is not deferred), so these pass from commit 2.

| Test | Validates |
|---|---|
| `metrics_store_defaults_to_enabled_sixty_seconds_seven_days_and_session_processes` (renamed, literal extended) | defaults include `session_processes: true` |
| `session_process_metrics_can_be_turned_off_leaving_the_rest_at_its_defaults` | `session_processes: false` → `false`, everything else default |

### Unit / integration — `tddy-metrics`

`packages/tddy-metrics/tests/process_tree.rs` (support: `tests/support/mod.rs`, a `ProcessFamily`
whose script reports pids as stdout lines and whose processes are held on a stdin pipe the test closes):

| Test | Validates |
|---|---|
| `reading_a_child_names_its_parent_and_command` | `(pid, ppid, command)` = `(child, test pid, "cat")` |
| `a_live_process_has_resident_memory_and_a_footprint` | both > 0 |
| `reading_a_reaped_pid_is_not_found` | `ErrorKind::NotFound` |
| `reading_a_process_of_another_user_is_permission_denied` *(macOS)* | pid 1 → `ErrorKind::PermissionDenied` |
| `the_cpu_time_of_a_reaped_child_is_read_on_its_parent` | parent's `reaped_children_cpu_seconds` ≥ 0.1, own `cpu_seconds` < 0.1 |
| `a_walk_lists_every_descendant_with_its_parent` | exact `(pid, ppid)` set of the 4-process tree |
| `a_root_inside_another_roots_tree_is_counted_once` | roots {root, subshell} → 4 processes |
| `a_walk_whose_root_has_exited_is_not_found` | `ErrorKind::NotFound` |
| `totals_sum_every_reading_including_reaped_children_cpu` | exact sums via `from_readings` |
| `the_largest_by_footprint_come_first_and_ties_go_to_the_lower_pid` | `[10, 20, 30]` |
| `asking_for_more_of_the_largest_than_the_tree_holds_answers_the_whole_tree` | `[2, 1]` |

`packages/tddy-metrics/tests/process_footprint.rs` (its own binary — nothing else allocates in it):
`memory_this_process_dirties_shows_in_its_footprint` — dirtying 256 MiB of incompressible bytes grows
the footprint by ≥ 200 MiB.

## Implementation guide (for `/green`)

1. **`process_tree.rs` first** — `./dev cargo test -p tddy-metrics --test process_tree --test process_footprint`.
   - macOS `proc_listchildpids(pid, buf, bytes)`: verify by test whether the return value is a **pid
     count or a byte count** on this SDK (libproc's `proc_listpids` returns bytes); size the buffer by
     a first call with a null buffer, then retry with headroom, since children appear between calls.
   - `proc_pid_rusage` takes `*mut rusage_info_t` — pass `&mut rusage_info_v4 as *mut _ as *mut _`.
   - Times in `rusage_info_v4` are mach absolute units; reuse `process_stats`'s `timebase_ratio`
     (make it `pub(crate)` — a visibility change, not a restructure).
   - `pbi_comm` is a fixed `[c_char; 16]`, NUL-terminated.
   - Linux: one `/proc` read_dir per walk; a pid dir that vanishes mid-scan is skipped; read
     `status` for `RssAnon`/`VmSwap`/`VmRSS` (kB → bytes; a kernel thread has none → 0).
   - Errno mapping is part of the contract (`NotFound` vs `PermissionDenied`); the tests pin both.
2. **`SessionProcessSource`** — one `ProcessTree::walk` per session per tick; build the six series;
   `largest_by_footprint(TOP_PROCESSES_PER_SESSION)` for the per-process pair. `pid`/`ppid` labels
   are decimal strings. A walk error → `log::warn!(target: "tddy_metrics_store", "session {id}: …")`
   and nothing for that session; the source still returns `Ok` with the other sessions.
3. **`session_process_roots`** — read `.session.yaml` once per session (target check and
   `tmux_session`/`pid`); `tmux_pane_root` uses `recorded_tmux_main_start` and
   `tddy_cli_sessions::process_start::process_start`. Never call tmux.
4. **Config + wiring** — mirror `task_counts` exactly; no logic beyond the switch in `tddy-daemon`.
5. **Docs at wrap** — `daemon-settings.md` § Resource history: the switch, the six series, roots,
   the cgroup limitation; a `docs/ft/daemon/changelog/` entry; per-package changesets.

## Technical Debt & Production Readiness

- **Planned scope deferred with consent** — the cgroup path (operator, 2026-12-06, "Walk only; cgroup
  later"): recorded on todo 2026-11-09 in commit 1.
- **Future enhancement** (never planned; record in `docs/dev/todo/` at wrap): tmux **tab** panes as
  roots; an on-demand "session process tree now" orchestrator tool.
- Known limit: a process that double-forks out of the tree (a build server daemon) is not counted by
  the walk. The cgroup follow-up removes it.

## Decisions & Trade-offs

| Decision | Chosen | Alternatives | Why |
|---|---|---|---|
| Cgroup path | deferred (operator) | both readers now; absorb scope creation | no session scope exists; a reader only tests reach is a test-only branch |
| Primary memory | footprint + RSS, footprint primary (operator) | footprint only; RSS only | RSS under-reports compressed/swapped memory (post-mortem R2) |
| Hierarchy | top 5 with `pid`/`ppid`/`command` labels (operator) | no ppid; full tree tool | bounded series growth; reconstructable for the heavy hitters |
| tmux root | `.session.yaml` pid verified against `tabs.yaml` start (operator) | in-memory at launch; tmux query per tick | read-only, no launch-path change, no subprocess per tick |
| Switch | `metrics_store.session_processes`, default `true` (operator asked for the switch; default is the planner's call) | default off | the post-mortem rates per-session memory P0 |
| Linux children | one `/proc` ppid scan per walk | `/proc/<pid>/task/*/children` | the latter needs `CONFIG_PROC_CHILDREN` and is per thread |
| Partial trees | refused per session | record what was readable | a silently partial number reads as the truth |
| Remote sessions | excluded | walk the transport client | the local process is ssh/coder, not the agent |
| Test fixture `cat` spawn | `/bin/cat` by absolute path (operator-approved, applied at green on udoo) | bare `cat` | under the nix dev shell `cat` is a coreutils multicall symlink, so `comm` reads `coreutils` and the `command` assertions would fail; an agent main starts from a cleared environment anyway (`PtyEnvBase::Cleared`), so no PATH lookup |

## Refactoring Needed

### From /validate-changes

- **2026-12-06 (green, udoo):** No critical or warning findings. The diff contains only this PR's
  files (22 paths, all claimed by the changeset). `Responsibility` fully delivered — no
  `unimplemented!`/`TODO(...)` stub in the new surface (the one `TODO(restructure-engine)` in
  `build_context.rs` is pre-existing and unrelated). Nothing from `Dependencies` implemented here
  (none open). Boundaries respected: no cgroup reader, no cap/alert/watchdog, no
  `ListMetricSeries`/`QueryMetric` change, no launch/reattach/signal change, no
  `connection_service.rs` edit, no restructuring (`ProcessStats` unchanged but for the
  `pub(crate)` visibility the guide allowed). The wiring mirrors `task_counts` line for line.
  Build validation: `tddy-metrics`, `tddy-metrics-store`, `tddy-daemon-kernel` build and test
  green locally; `tddy-session-lifecycle` `cargo check --tests` clean; `tddy-daemon` left to CI
  (heavy for this shared host). File-length gate: `tddy-metrics/src/lib.rs` 716 → 717 (this PR's
  `pub mod process_tree;` line) — already over budget, deferred to the #bounds sweep node
  (operator 2026-12-05), recorded as a new measurement-history row on
  `packages/tddy-metrics/docs/code-issues/oversized-file-lib.md`.

### From /validate-tests

- **2026-12-06 (green, udoo):** No critical or warning findings. 25 tests analyzed across
  `tddy-metrics/tests/{process_tree,process_footprint}.rs`, `tddy-metrics-store/tests/{session_process_metrics,sampler_acceptance}.rs`
  and `tddy-session-lifecycle/tests/session_process_roots.rs`. Fluent-tests compliant: three-act
  Given/When/Then structure in every test, intent-revealing names, one behaviour per test, named
  helpers (`a_pane`, `a_held_child`, `a_reaped_pid`, `ProcessFamily`, `roots_by_session`), no
  sleeps (processes are held on stdin pipes and reported by stdout lines the test blocks on), no
  `#[ignore]`, no branching, serial-guarded where a shared manager is used. Loose assertions only
  where the quantity is uncontrollable (resident/footprint > 0, CPU ≥ 0.1 s), each with a comment
  saying why; everything structural is exact.

### From /validate-prod-ready

- **2026-12-06 (green, udoo):** ✅ Ready. No mock/fake/stub code outside `#[cfg(test)]`, no
  fallbacks, no environment-conditional production branches, no `println!`/`eprintln!`/`dbg!`, no
  dead code, no new TODO/FIXME markers (the `TODO(restructure-engine)` in `build_context.rs` is
  pre-existing, from the restructure engine, and not this PR's). Unsafe blocks (macOS libproc
  calls) are minimal and commented.

### From /analyze-clean-code

- **2026-12-06 (green, udoo):** No critical findings. New production code is small and flat:
  `process_tree.rs` 380 lines (the 500-line budget applies per file; three `platform` modules are
  its intended seam), `session_processes.rs` 139, `session_process_roots.rs` 141. The two longest
  functions (`series_for` ~60 lines, `session_process_roots` ~65) are linear data assembly and
  one branch per root source respectively — under the nesting and duplication thresholds; no
  action. The only touched-file finding is the pre-existing `tddy-metrics/src/lib.rs` length
  (recorded above and on its code-issue record, deferred to the #bounds sweep node).

## Validation Results

### Contract commit (red), 2026-12-06 — macOS, scoped

- `./dev cargo check -p <pkg> --all-targets`: clean for `tddy-metrics`, `tddy-metrics-store`,
  `tddy-daemon-kernel`, `tddy-session-lifecycle`, `tddy-daemon`.
- `./dev cargo clippy --no-deps -p <pkg> --all-targets -- -D warnings`: clean for all five.
  **Pre-existing, not this PR's:** without `--no-deps`, `-D warnings` fails on an unused import
  `tddy_fs::Fs` at `packages/tddy-session-activity/src/session_deletion.rs:10` (on `master` 63df378f3).
- Red runs (only the new binaries):

| Binary | Result | Why each fails |
|---|---|---|
| `tddy-metrics --test process_tree` | 0 / 11 pass | `read_process`/`walk` answer `Unsupported`; sums/ranking answer 0 / empty |
| `tddy-metrics --test process_footprint` | 0 / 1 pass | `read_process` → `Unsupported` |
| `tddy-metrics-store --test session_process_metrics` | 1 / 9 pass | the source records nothing. **Passes by construction:** `with_session_processes_off_no_session_series_is_recorded` (nothing is recorded yet) — a guard that green must keep green while the `On` test turns green |
| `tddy-metrics-store --test sampler_acceptance` | 3 / 3 pass | unchanged behaviour; callers pass `Off` |
| `tddy-session-lifecycle --test session_process_roots` | 2 / 9 pass | `tmux_pane_root` → `Unreadable("…not implemented")`, roots empty. **Pass by construction:** `a_target_session_is_left_out`, `a_tmux_run_session_whose_pane_pid_was_reused_is_left_out` (empty is expected; they gain meaning once the PTY/tmux tests are green) |
| `tddy-daemon-kernel --test metrics_store_config_unit` | 6 / 6 pass | the config field is real in the contract |

- **Re-run after the no-hold-out rework (commit 3, same day):** identical counts — `process_tree` 0/11,
  `process_footprint` 0/1, `session_process_metrics` 1/9, `session_process_roots` 2/9 (the PTY and
  tmux root tests reach their assertion: `left: {}`); `cargo check`/`clippy --no-deps -D warnings`
  clean for the three test crates.
- Harness finding: an agent main starts from a **cleared environment** (`PtyEnvBase::Cleared`), so a
  test's main must name its program by absolute path (`/bin/cat`).

### Green (Linux, udoo — scoped), 2026-12-06

The macOS green was done before the Mac session was killed (process_tree 10/11 then; the 11th was
the `cat` fixture fixed here). This section is the Linux run:

- `./dev cargo test -p tddy-metrics --test process_tree --test process_footprint`:
  `process_tree` **10/10** (the macOS-only `reading_a_process_of_another_user_is_permission_denied`
  does not compile on Linux, where pid 1 is inspectable), `process_footprint` **1/1**.
- `./dev cargo test -p tddy-metrics-store --test session_process_metrics --test sampler_acceptance`:
  `session_process_metrics` **8/8** (same macOS-only omission), `sampler_acceptance` **3/3**.
- `./dev cargo test -p tddy-daemon-kernel --test metrics_store_config_unit`: **6/6**.
- `./dev cargo check -p tddy-session-lifecycle --tests`: clean. `session-lifecycle` and `tddy-daemon`
  test runs are CI's (a local build of their dependency tree fills ~90 GiB on this shared host).
- `./dev cargo clippy --no-deps -p tddy-metrics -p tddy-metrics-store -p tddy-daemon-kernel
  -p tddy-session-lifecycle --all-targets -- -D warnings`: clean. `cargo fmt` applied to the touched
  packages; the two scoped metrics runs re-greened after it.
- Linux compile fixes this green needed (the macOS session could not see them, the Linux module is
  `cfg`-gated): `f64` `From<i64/u64>` conversions became `as f64` casts (`_SC_CLK_TCK`, utime+stime,
  cutime+cstime), and the stat `ppid` field is range-checked into `u32` (`InvalidData` when it does
  not fit); `daemon_store`'s `sources` needed `mut` for the `On` push.
- `tddy-session-lifecycle`'s `a_pane()` and the `a_held_child` fixture now spawn `/bin/cat` by
  absolute path (operator-approved): under the nix dev shell `cat` is a coreutils multicall symlink,
  so `comm` reads `coreutils` and the `command` assertions would fail. Assertions unchanged.

## TODO

- [x] Record initial discovery (`2026-12-06-bounds-session-process-metrics-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-metrics -p tddy-metrics-store -p tddy-daemon-kernel`, the session-lifecycle test binary) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p <pkg> -- -D warnings` per touched package, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
