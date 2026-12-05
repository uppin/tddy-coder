# Changeset: the daemon keeps a week of resource history in daily SQLite files

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — new crate with a SQLite I/O seam and file rotation through the tddy-fs port, platform-specific process reads (Linux /proc, macOS proc_pidinfo), config section, runtime-task wiring in tddy-daemon (and so Desktop)
**Streak**: `#bounds` 7/13 — `feature/bounds/metrics-store`
**PR**: #1139 — https://github.com/uppin/tddy-coder/pull/1139
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

## Initial Discovery

[2026-12-04-bounds-metrics-store-initial-discovery.md](./2026-12-04-bounds-metrics-store-initial-discovery.md) — Exploration 2 (tddy-metrics, SQLite patterns, data dir and config, background tasks) is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-metrics/docs/code-issues/`, `packages/tddy-daemon/docs/code-issues/complexity-mount-host-build-session-host.md` | **⚠ DURING.** The sampler is a new `RuntimeTasks` loop in `runtime/tasks.rs`; `mount_host` is not touched. |
| `#fs-port` rule (`tests/fs_port.rs`) | **⚠ DURING.** The store deletes and lists day files through `tddy_fs::Fs`, never `std::fs`; `rusqlite::Connection::open` is allowed. |

## Affected Packages

- **tddy-metrics-store** (new): `README.md` — store, day files, retention, sampler, sources
- **tddy-metrics**: `src/process_stats.rs` (new) — cross-platform process reader; `process_open_fds` uses it
- **tddy-daemon-kernel**: `src/config.rs` — `metrics_store:` section
- **tddy-daemon**: `src/runtime/tasks.rs`, `src/runtime/build_context.rs`, `src/runtime.rs` — sampler loop, store handle; `dev.daemon.yaml`
- **tddy-desktop**: no code change expected — it runs the same `RuntimeTasks` (verify in pass 2)
- Root `Cargo.toml` — member

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-metrics-store.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-metrics-store.md)
- [docs/ft/daemon/daemon-settings.md](../../ft/daemon/daemon-settings.md)
- [docs/ft/desktop/tddy-desktop-tauri.md](../../ft/desktop/tddy-desktop-tauri.md)

## Summary

A new crate `tddy-metrics-store` keeps one SQLite file per UTC day under `<tddy data dir>/metrics/`, deletes
files past the retention (7 days), answers series listings and range queries across files, and runs a
sampler (every 60 s) over pluggable sources: process (resident memory, descriptors, threads, CPU time),
tasks (tokio alive tasks, `TaskRegistry` by state), disk (data-dir filesystem free/total, metrics-dir
bytes) and limits (every `tddy-limits` reading). `tddy-metrics` gains the process reader, which also fixes
`process_open_fds` on macOS. It is on by default in every daemon, Desktop included.

## Background

The 2026-12-04 incident left no memory history; `process_open_fds` is 0 on macOS; Desktop starts no
registry. SQLite (`rusqlite 0.32` bundled) and `sysinfo 0.33` are already in the tree; `libc` provides
`proc_pidinfo` on macOS; tokio 1.52 provides `num_alive_tasks()`. Operator (2026-12-04): 60 s / 7 days /
always on.

## Responsibility

- `tddy_metrics_store::MetricsStore` — `open(fs, dir, StoreConfig, now)`, `dir()`, `record(at, &[Sample])`, `list_series(TimeRange)`, `query(&SeriesQuery) -> QueryAnswer`, `purge_expired(now)`.
- `tddy_metrics_store::{StoreConfig, Sample, SeriesKind, SeriesInfo, SeriesQuery, Aggregate, TimeRange, Point, QueryAnswer, StoreError}`; `Aggregate::{Avg, Min, Max, Last, Rate}` (Rate on counters only, `StoreError::NotACounter` otherwise); `SeriesQuery::max_points` + `QueryAnswer::truncated` (the cap n12 relies on).
- `tddy_metrics_store::{MetricsSampler, SampleSource, TaskCounts, METRICS_DIR, daemon_store}` and the sources `ProcessSource`, `TaskSource`, `DiskSource`, `LimitsSource`.
- `tddy_metrics::process_stats::{ProcessStats, ProcessSnapshot}`; `process_open_fds` read through it (correct on macOS).
- `tddy_daemon_kernel::config::MetricsStoreConfig` (`enabled`, `sample_interval_secs`, `retention_days`, `is_default`, `validate`) and `DaemonConfig::metrics_store`.
- `tddy_daemon::DaemonRuntime::metrics_store: Option<Arc<MetricsStore>>` and the wiring call that opens it (`daemon_store`) and runs its sampler in `RuntimeTasks` — Desktop inherits it through `runtime::build`.

## Boundaries

- No orchestrator tool (n12); no LiveKit or RPC counters (n13 adds a `DaemonMetrics` source).
- `MetricsServer` and `metrics.listen` are unchanged (only the fd value is fixed).
- Does not register new limits (n8–n11 do; this node samples whatever is registered).

## Placement

**Streak:** `#bounds` — n7 of 13
**Unit:** stack `limits` — position 2 of 8 (n1 · **n7** · n8 · n9 · n10 · n11 · n12 · n13)
**Base:** `feature/bounds/limits` (n1)
**Why stacked:** `LimitsSource` reads n1's `LimitRegistry`; n12 and n13 consume this store.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` (#1131) limits | `LimitRegistry::{process, readings}`, `LimitReading` in `tddy-limits` | `LimitsSource` turns each reading into `tddy_limit_*` samples; the sampler test registers a limit and expects its series | add limit kinds, change `LimitReading`, or register limits of other components |

## Draft PR contract

The first push publishes the Responsibility surface with `// TODO(metrics-store): implement` bodies, the
config struct (parsed, defaulted, not yet acted on), the crate skeleton and member entry, and the failing
tests below. Builds and lints clean, so n8–n13 can be cut on it.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green — `one_tick_records_process_task_disk_and_limit_series` exercises n1's registry readings.
**Concurrent with:** n8, n9, n10, n11
**Blocks:** n12 (its tools query this store), n13 (its source plugs into this sampler).

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

## Scope

- [x] Store: day files, rotation, retention, list, query with step aggregates
- [x] Process reader (Linux + macOS) and the fd fix
- [x] Sampler + four sources
- [x] Config section with defaults and validation
- [x] Daemon runtime task + store handle (Desktop inherits)
- [ ] Docs: `daemon-settings.md` section, `dev.daemon.yaml` example (at wrap)

## Technical Changes

### State A

- `tddy-metrics/src/lib.rs:197-208` `count_open_fds` reads `/proc/self/fd` → 0 on macOS; `tests/endpoint.rs:133-145` asserts ≥ 3 under `cfg(unix)`.
- No sampler loop for memory/threads anywhere; `sysinfo` used by `tddy-host-service/src/host_stats.rs` (host-level) and `tddy-cli-sessions/src/process_start.rs` (per-process start time).
- SQLite stores (`tddy-semantic-index`, `tddy-session-catalog`, `tddy-model-registry`) have no rotation/retention; log rotation precedent `tddy-log/src/log_backend.rs:728-797`.
- `DaemonConfig` (`tddy-daemon-kernel/src/config.rs:69-226`) is `deny_unknown_fields`; `metrics: Option<MetricsConfig>` requires `listen`.
- `RuntimeTasks` (`tddy-daemon/src/runtime/tasks.rs:45-65`) spawns periodic loops (`spawn_lsp_idle_reaper` pattern, `:296-323`); Desktop runs `runtime::build` and aborts `RuntimeTaskHandles` on quit.
- Data dir: `tddy_data_dir_for` (`tddy-daemon/src/runtime/env.rs:74-93`); no `metrics/` directory yet.

### State B

- `<data dir>/metrics/2026-12-04.sqlite` etc.; each file: `series(id, name, labels_json, kind, unit)`, `samples(series_id, ts_ms, value)` with an index on `(series_id, ts_ms)`; WAL; one writer.
- A sample's UTC date picks its file; a day change opens the next file and purges expired ones; startup purges too.
- Queries open the day files the range covers (read-only), merge in time order, and aggregate per step.
- Every daemon (and Desktop) records within one interval of start unless `metrics_store.enabled: false`.

### Delta

- **tddy-metrics-store** (new): `src/{lib,store,day_file,query,sampler,sources}.rs`; `tests/{store_acceptance,sampler_acceptance,fs_port}.rs`.
- **tddy-metrics**: `src/process_stats.rs`; `count_open_fds` replaced; `tests/process_stats.rs`.
- **tddy-daemon-kernel**: `MetricsStoreConfig`, default, validation (`sample_interval_secs ≥ 10`, `retention_days ≥ 1`); `tests/metrics_store_config_unit.rs`.
- **tddy-daemon**: open the store under the data dir, spawn the sampler in `RuntimeTasks`; `tests/metrics_store_acceptance.rs`.

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `TODO(metrics-store)` bodies; do not
rename or re-shape the surface. Build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`. No new crate is needed: `rusqlite 0.32` (bundled),
`sysinfo 0.33` and `libc` are already in the tree.

1. **UTC day of an instant** — `packages/tddy-metrics-store/src/store.rs`. Days since the epoch =
   `secs / 86_400`; turn that into `YYYY-MM-DD` with Howard Hinnant's `civil_from_days` (a dozen lines,
   no crate). The file for a sample is `<dir>/<YYYY-MM-DD>.sqlite`.
2. **Schema** (per day file, `CREATE … IF NOT EXISTS` on open): `series(id INTEGER PRIMARY KEY, name TEXT,
   labels TEXT /* canonical JSON of the BTreeMap */, kind TEXT, unit TEXT, UNIQUE(name, labels))`;
   `samples(series_id INTEGER, ts_ms INTEGER, value REAL)`; `CREATE INDEX … ON samples(series_id, ts_ms)`.
   `PRAGMA journal_mode=WAL`, `synchronous=NORMAL`.
3. **`open`** — `fs.create_dir_all(dir)`, then `purge_expired(now)`. Keep the current day's
   `rusqlite::Connection` in a `Mutex<Option<(String /*day*/, Connection)>>`.
4. **`record`** — find the day of `at`; if it differs from the open one, open that day's file (and
   `purge_expired(at)`); in one transaction upsert each series row and insert the sample.
5. **`purge_expired(now)`** — `fs.read_dir(dir)`, parse `YYYY-MM-DD.sqlite` names, delete (`fs.remove_file`,
   plus `-wal`/`-shm` siblings) every day older than `today - (retention_days - 1)`. Never touch other files.
6. **`list_series` / `query`** — open the day files the range covers **read-only**
   (`OpenFlags::SQLITE_OPEN_READ_ONLY`; the current day through the writer connection or a read-only one),
   merge across days. `query`: the exact `(name, labels)` series; without `step` every sample in time
   order; with `step` bucket by `floor((ts - from) / step)` and fold by the aggregate, the point's time
   being the bucket start. `Rate`: per bucket `(last - first) / (last_ts - first_ts)` in seconds — refuse
   with `StoreError::NotACounter` unless the series kind is `Counter`. Stop at `max_points` and set
   `truncated`.
   → `./dev cargo test -p tddy-metrics-store --test store_acceptance`
7. **Process reader** — `packages/tddy-metrics/src/process_stats.rs`. Linux: resident = `statm` field 2 ×
   page size (`libc::sysconf(_SC_PAGESIZE)`), threads = `/proc/self/status` `Threads:`, CPU = `/proc/self/stat`
   utime+stime ÷ `_SC_CLK_TCK`, fds = entries of `/proc/self/fd`. macOS: `libc::proc_pidinfo(getpid(),
   PROC_PIDTASKINFO, 0, &mut proc_taskinfo, size)` → `pti_resident_size`, `pti_threadnum`,
   `pti_total_user + pti_total_system` (nanoseconds — check the unit on this macOS; mach ticks on Apple
   Silicon need `mach_timebase_info`), fds = entries of `/dev/fd`. Then make `count_open_fds` in
   `lib.rs` use `ProcessStats::sample()`. → `./dev cargo test -p tddy-metrics`
8. **Sources** — `src/sources.rs`: map the snapshot / task counts / limits into `Sample`s with the series
   names in the module doc. Disk: `sysinfo::Disks::new_with_refreshed_list()` and pick the mount with the
   longest prefix of `data_dir` (see `select_mount_for_path` in
   `packages/tddy-host-service/src/host_stats.rs` — copy the rule, do not depend on that crate); metrics
   dir size = sum of `fs.metadata(..).len` over `fs.read_dir(metrics_dir)`. `tokio_alive_tasks` from
   `tokio::runtime::Handle::try_current()` (skip when there is no runtime).
9. **Sampler** — `tick`: call each source; on `Err` `log::warn!` with its `name()` and go on; record all
   samples at `at` in one `record` call; answer the count. `run`: `tokio::time::interval(interval)` with
   `MissedTickBehavior::Skip`, `tick(SystemTime::now())` on each, log errors, never return early.
   → `./dev cargo test -p tddy-metrics-store`
10. **Config** — `packages/tddy-daemon-kernel/src/config.rs`: replace the derived `Default` with one giving
    `enabled: true, sample_interval_secs: 60, retention_days: 7`; `validate` refuses `sample_interval_secs
    < 10` naming `metrics_store.sample_interval_secs` and `10`, and `retention_days == 0` naming
    `metrics_store.retention_days`. → `./dev cargo test -p tddy-daemon-kernel --test metrics_store_config_unit`
11. **Daemon wiring** — `packages/tddy-daemon/src/runtime/build_context.rs` / `runtime/tasks.rs`: when
    `config.metrics_store.enabled`, call `tddy_metrics_store::daemon_store(Arc::new(DiskFs),
    &tddy_data_dir, StoreConfig { retention_days }, tddy_limits::LimitRegistry::process(), tasks,
    SystemTime::now())` (`tasks`: a closure counting `TaskRegistry::list()` by state); store the `Arc` in
    `DaemonRuntime::metrics_store`; add `sampler.run(Duration::from_secs(sample_interval_secs))` to
    `RuntimeTasks` so `abort_all` stops it. A failed open logs an error and leaves the store `None` (the
    daemon still starts). Also attach the process `LimitRegistry` to `DaemonMetrics` with
    `with_limits` where `DaemonMetrics` is built. Document `metrics_store:` in `dev.daemon.yaml` and
    `docs/ft/daemon/daemon-settings.md` (at wrap).
12. **Gates** — `./test -p tddy-metrics-store -p tddy-metrics -p tddy-daemon-kernel -p tddy-daemon`;
    clippy `--no-deps` on those four; `./dev cargo fmt`.

Do **not**: register limits here, add RPC or LiveKit counters (n13 #1145), or tools (n12 #1144).

## Implementation Milestones

- [x] Store write/list/query in one day file
- [x] Rotation + retention across day files
- [x] Step aggregates incl. `rate` on counters
- [x] Process reader on Linux and macOS; `process_open_fds` correct on macOS
- [x] Sampler and sources
- [x] Config + daemon wiring

## Testing Plan

Store and query: integration tests over a temp dir with explicit timestamps (no clock reads). Sampler:
in-process with injected sources plus one test over the real `ProcessSource`. Config: unit tests. Daemon:
one acceptance test starting the runtime with a short interval over a temp data dir and reading the file.
No LiveKit.

## Acceptance Tests

Approved by the operator 2026-12-04.

**tddy-metrics-store** — `packages/tddy-metrics-store/tests/store_acceptance.rs` (explicit timestamps, temp dirs)
- `samples_recorded_on_two_utc_days_land_in_two_day_files` — ✅
- `a_range_query_across_midnight_returns_both_days_in_time_order` — ✅
- `opening_the_store_deletes_day_files_older_than_the_retention_and_keeps_the_rest` — ✅ (keeps the last 7 UTC days, today included)
- `a_day_change_while_recording_purges_the_expired_file` — ✅
- `listing_names_every_series_in_the_range_with_its_labels_kind_and_first_and_last_sample` — ✅
- `a_stepped_query_aggregates_each_step_by_max` — ✅
- `rate_over_a_counter_returns_the_per_second_increase` — ✅
- `rate_over_a_gauge_is_refused_naming_the_kind` — ✅
- `labels_select_one_series_among_several_of_the_same_name` — ✅
- `an_answer_past_its_point_limit_is_truncated_and_says_so` — ✅

**tddy-metrics-store** — `packages/tddy-metrics-store/tests/sampler_acceptance.rs`
- `one_tick_records_process_task_disk_and_limit_series` — ✅
- `the_daemon_store_writes_todays_metrics_file_on_its_first_tick` — ✅
- `a_failing_source_does_not_stop_the_others_from_being_recorded` — ✅

**tddy-metrics** — `packages/tddy-metrics/tests/process_stats.rs`
- `the_process_reports_its_resident_memory_threads_and_descriptors` — ✅
- `cpu_time_does_not_go_backwards` — ✅
- (pre-existing, `tests/endpoint.rs`) `open_file_descriptors_are_sampled_at_scrape_time` — ✅ on macOS on master; this node fixes it

**tddy-daemon-kernel** — `packages/tddy-daemon-kernel/tests/metrics_store_config_unit.rs`
- `metrics_store_defaults_to_enabled_sixty_seconds_and_seven_days` — ✅
- `a_sample_interval_below_ten_seconds_is_refused_by_name` — ✅
- `a_retention_of_zero_days_is_refused_by_name` — ✅
- `the_store_can_be_turned_off`, `an_unknown_key_under_metrics_store_is_refused` — ✅ guards

## Technical Debt & Production Readiness

- **Link revisions (6h):** (1) n2 (livekit-upgrade) was dropped from the streak, so this node's base is n1
  (#1131) directly; (2) the daemon's store assembly is `tddy_metrics_store::daemon_store` (tddy-daemon is
  wiring-only — `packages/tddy-daemon/CLAUDE.md`), so its tests replace the planned daemon-level
  acceptance test and the daemon only adds the call and the `DaemonRuntime::metrics_store` handle;
  (3) retention keeps the last N UTC days including today; (4) the store owns the point cap
  (`SeriesQuery::max_points`, `QueryAnswer::truncated`) that n12 (#1144) exposes.
- **Pre-existing failure this node fixes:** `tddy-metrics/tests/endpoint.rs`
  `open_file_descriptors_are_sampled_at_scrape_time` on macOS.

## Restructuring

File-length gate (step 3.5): `store.rs` was created at 586 production lines. Split engine-driven
(`tddy-tools restructure`, warm index; `check --deep` clean, `verify --against` before-tip: every
statement accounted for, comment count unchanged 29 → 29): the day-math, connection and
step-aggregation helpers moved to a new `src/query.rs` (177 lines) via one `move_item` intent.
`store.rs` is now 428 total lines; `tddy-metrics-store` tests stay 14/14 green.

## Refactoring Needed

### From /validate-changes

_(none yet)_

### From /validate-tests

_(none yet)_

### From /validate-prod-ready

_(none yet)_

### From /analyze-clean-code

_(none yet)_

## Validation Results

### /validate-changes

2026-12-05: stack gate clean (base merged in, `origin/feature/bounds/limits..HEAD` is this PR's
commits plus the merge only); every `TODO(metrics-store)` body implemented, no parent-owned
surface added, no boundary trespass. Scoped gates: `./test -p tddy-metrics-store -p tddy-metrics
-p tddy-daemon-kernel -p tddy-daemon` all green; clippy `--all-targets -D warnings` on the four
packages and `cargo fmt --check` clean.

### /validate-tests

_(not run)_

### /validate-prod-ready

_(not run)_

### /analyze-clean-code

_(not run)_

## Decisions & Trade-offs

- **One file per UTC day** (operator: "daily-rotated"): retention is a file delete, no `DELETE` + `VACUUM`.
- **Samples carry their own timestamp**; the store never reads the clock — rotation follows the sample's date, which keeps tests deterministic.
- **New crate, not inside `tddy-metrics`**: keeps SQLite out of the Prometheus crate and out of `tddy-rpc`'s dependency closure.
- **CPU time and metrics-dir size** are recorded beyond the operator's list because they cost nothing and explain the rest.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-metrics-store-initial-discovery.md`)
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
- [x] Run the touched packages' tests (`./test -p tddy-metrics-store`, `./test -p tddy-metrics`, `./test -p tddy-daemon-kernel`, `./test -p tddy-daemon`) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p tddy-metrics-store -- -D warnings`, `cargo clippy -p tddy-metrics -- -D warnings`, `cargo clippy -p tddy-daemon-kernel -- -D warnings`, `cargo clippy -p tddy-daemon -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
