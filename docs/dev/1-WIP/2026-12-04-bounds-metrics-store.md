# Changeset: the daemon keeps a week of resource history in daily SQLite files

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — new crate with a SQLite I/O seam and file rotation through the tddy-fs port, platform-specific process reads (Linux /proc, macOS proc_pidinfo), config section, runtime-task wiring in tddy-daemon (and so Desktop)
**Streak**: `#bounds` 8/14 — `feature/bounds/metrics-store`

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

- `tddy_metrics_store::MetricsStore` — `open(fs, dir, StoreConfig) -> Result<Self>`, `record(at: SystemTime, &[Sample])`, `list_series(TimeRange) -> Vec<SeriesInfo>`, `query(&SeriesQuery) -> QueryAnswer`, `purge_expired(now)`.
- `tddy_metrics_store::{StoreConfig, Sample, SeriesKind, SeriesInfo, SeriesQuery, Aggregate, TimeRange, Point, QueryAnswer, StoreError}`; `Aggregate::{Avg, Min, Max, Last, Rate}` (Rate valid on counters only).
- `tddy_metrics_store::{MetricsSampler, SampleSource}` and the sources `ProcessSource`, `TaskSource`, `DiskSource`, `LimitsSource`.
- `tddy_metrics::process_stats::{ProcessStats, ProcessSnapshot}`.
- `tddy_daemon_kernel::config::MetricsStoreConfig` (`enabled`, `sample_interval_secs`, `retention_days`) and `DaemonConfig::metrics_store`.
- The daemon's sampler runtime task and `Runtime::metrics_store: Option<Arc<MetricsStore>>`.

## Boundaries

- No orchestrator tool (n13); no LiveKit or RPC counters (n14 adds a `DaemonMetrics` source).
- `MetricsServer` and `metrics.listen` are unchanged (only the fd value is fixed).
- Does not register new limits (n9–n12 do; this node samples whatever is registered).

## Placement

**Streak:** `#bounds` — n8 of 14
**Unit:** stack `limits` — position 3 of 9 (n1 · n2 · **n8** · n9 · n10 · n11 · n12 · n13 · n14)
**Base:** `feature/bounds/livekit-upgrade` (n2)
**Why stacked:** `LimitsSource` reads n1's `LimitRegistry`; n13 and n14 consume this store. Above n2 only for line order (no dependency on n2).

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` limits | `LimitRegistry::{process, readings}`, `LimitReading` in `tddy-limits` | `LimitsSource` turns each reading into `tddy_limit_*` samples; the sampler test registers a limit and expects its series | add limit kinds, change `LimitReading`, or register limits of other components |

## Draft PR contract

The first push publishes the Responsibility surface with `// TODO(metrics-store): implement` bodies, the
config struct (parsed, defaulted, not yet acted on), the crate skeleton and member entry, and the failing
tests below. Builds and lints clean, so n9–n14 can be cut on it.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green — `one_tick_records_process_task_disk_and_limit_series` exercises n1's registry readings.
**Concurrent with:** n9, n10, n11, n12
**Blocks:** n13 (its tools query this store), n14 (its source plugs into this sampler).

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] Store: day files, rotation, retention, list, query with step aggregates
- [ ] Process reader (Linux + macOS) and the fd fix
- [ ] Sampler + four sources
- [ ] Config section with defaults and validation
- [ ] Daemon runtime task + store handle (Desktop inherits)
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

## Implementation Milestones

- [ ] Store write/list/query in one day file
- [ ] Rotation + retention across day files
- [ ] Step aggregates incl. `rate` on counters
- [ ] Process reader on Linux and macOS; `process_open_fds` correct on macOS
- [ ] Sampler and sources
- [ ] Config + daemon wiring

## Testing Plan

Store and query: integration tests over a temp dir with explicit timestamps (no clock reads). Sampler:
in-process with injected sources plus one test over the real `ProcessSource`. Config: unit tests. Daemon:
one acceptance test starting the runtime with a short interval over a temp data dir and reading the file.
No LiveKit.

## Acceptance Tests

**tddy-metrics-store** — `packages/tddy-metrics-store/tests/store_acceptance.rs`
- `samples_recorded_on_two_utc_days_land_in_two_day_files`
- `a_range_query_across_midnight_returns_both_days_in_time_order`
- `opening_the_store_deletes_day_files_older_than_the_retention_and_keeps_the_rest`
- `a_day_change_while_recording_purges_the_expired_file`
- `listing_names_every_series_in_the_range_with_its_labels_kind_and_first_and_last_sample`
- `a_stepped_query_aggregates_each_step_by_max`
- `rate_over_a_counter_returns_the_per_second_increase`
- `rate_over_a_gauge_is_refused_naming_the_kind`
- `labels_select_one_series_among_several_of_the_same_name`

**tddy-metrics-store** — `packages/tddy-metrics-store/tests/sampler_acceptance.rs`
- `one_tick_records_process_task_disk_and_limit_series`
- `a_failing_source_does_not_stop_the_others_from_being_recorded`

**tddy-metrics** — `packages/tddy-metrics/tests/process_stats.rs`
- `the_process_reports_its_resident_memory_threads_and_descriptors` (non-zero on Linux and macOS)
- (existing `tests/endpoint.rs`) `open_file_descriptors_are_sampled_at_scrape_time` passes on macOS

**tddy-daemon-kernel** — `packages/tddy-daemon-kernel/tests/metrics_store_config_unit.rs`
- `metrics_store_defaults_to_enabled_sixty_seconds_and_seven_days`
- `an_unknown_key_under_metrics_store_is_refused`
- `a_sample_interval_below_ten_seconds_is_refused_by_name`

**tddy-daemon** — `packages/tddy-daemon/tests/metrics_store_acceptance.rs`
- `a_daemon_with_default_config_writes_todays_metrics_file`
- `a_daemon_with_the_store_disabled_writes_no_metrics_file`

## Technical Debt & Production Readiness

_(populated during development)_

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

_(not run)_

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
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-metrics-store`, `./test -p tddy-metrics`, `./test -p tddy-daemon-kernel`, `./test -p tddy-daemon`) — verify 100% pass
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
