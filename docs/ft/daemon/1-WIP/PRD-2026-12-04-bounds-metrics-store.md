# The daemon keeps a week of resource history in daily SQLite files - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#bounds` 7/13 (`feature/bounds/metrics-store`)

## Affected Features

- [docs/ft/daemon/daemon-settings.md](../daemon-settings.md) — new `metrics_store:` section; `process_open_fds` on macOS
- [docs/ft/desktop/tddy-desktop-tauri.md](../../desktop/tddy-desktop-tauri.md) — Desktop's embedded daemon records history too

## Summary

Every daemon — including the one Tddy Desktop embeds — samples itself every **60 s** and appends the
samples to a SQLite time-series file for the current UTC day, `<tddy data dir>/metrics/YYYY-MM-DD.sqlite`.
Files older than **7 days** are deleted. Each sample is a named series with labels and a kind (gauge or
counter): process resident memory, open descriptors, threads and CPU time; live tokio tasks and
`TaskRegistry` tasks by state; free and total disk of the data directory's filesystem and the metrics
directory's own size; and every limit registered with `tddy-limits` (depth, high-water, rejected,
dropped). The store answers "list the series recorded in a range" and "points of one series over a
range, optionally aggregated per step" — the queries the orchestrator tools (n12) expose.

## Background

The 2026-12-04 Desktop incident left only logs: memory was never recorded, so growth could only be
correlated with log volume. `process_open_fds` reads `/proc/self/fd` and is 0 on macOS, where Desktop
runs; Desktop starts no metrics registry at all. Operator decisions 2026-12-04: 60 s samples, 7 days
retention, always on.

## Proposed Changes

### What's Changing

- New crate `tddy-metrics-store`: the day-file store (rusqlite 0.32 bundled — already in the tree),
  rotation by the sample's UTC date, retention purge, range queries across files, series listing.
- A sampler with pluggable sources (process, tasks, disk, limits), run as a daemon runtime task.
- `tddy-metrics`: a cross-platform process reader (Linux `/proc`, macOS `proc_pidinfo` + `/dev/fd`);
  `process_open_fds` uses it, so it is correct on macOS.
- `daemon.yaml`: `metrics_store: { enabled, sample_interval_secs, retention_days }`, defaults
  `true / 60 / 7`, independent of `metrics.listen`.
- Desktop's embedded runtime starts the same sampler.

### What's Staying the Same

- The Prometheus listener and its families (only the fd value changes on macOS).
- Log rotation and every other store under the data dir.

## Impact Analysis

### Technical Impact

New crate; `tddy-metrics`, `tddy-daemon-kernel` (config), `tddy-daemon` (runtime task + store handle),
`tddy-desktop` (wiring). Disk: ~series × 1,440 rows/day ≈ a few MB per day, ≤ 7 files.

### User Impact

None in the UI. Operators and orchestrators (n12) can read a week of history.

## Implementation Plan

One PR: store + sampler + process reader + config + daemon and Desktop wiring.

## Acceptance Criteria

- [ ] A daemon with default config writes today's metrics file within one interval of starting, holding resident memory, descriptors, threads, tasks, disk and limit series.
- [ ] Samples taken on two UTC days land in two files; a range query across midnight returns both days' points in order.
- [ ] At startup and at each day change, files older than the retention are deleted and nothing newer is.
- [ ] Series listing for a range names every series recorded in it with its labels, kind, unit and first/last sample time.
- [ ] A query with a step aggregates points per step by avg, min, max or last.
- [ ] On macOS the process reader reports non-zero resident memory, threads and descriptors, and `/metrics` serves a non-zero `process_open_fds`.
- [ ] `metrics_store.enabled: false` writes nothing; an unknown key under `metrics_store` is refused at load.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-metrics-store.md` (changeset)
