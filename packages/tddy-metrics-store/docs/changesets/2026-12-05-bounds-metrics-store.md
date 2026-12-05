# 2026-12-05 — Daily SQLite resource history with retention and a sampler

**Type:** Feature · PR [#1139](https://github.com/uppin/tddy-coder/pull/1139) (`#bounds` 7/13)

New crate. `MetricsStore` keeps one SQLite file per UTC day (`<dir>/YYYY-MM-DD.sqlite`, WAL,
`series` + `samples` tables) under a retention: opening the store and crossing a day while
recording purge files older than the last `retention_days` UTC days, today included, through
the `tddy_fs::Fs` port. `list_series` and `query` merge across the day files a range covers;
stepped queries fold each step with avg/min/max/last, or `rate` on counters only
(`StoreError::NotACounter` otherwise), and answers past `max_points` carry `truncated`.
`MetricsSampler` ticks pluggable `SampleSource`s (process, tasks, disk, limits) — a failing
source is logged and costs only its own series — and `daemon_store` assembles the daemon's
store under `<data dir>/metrics`. Cross-package entry:
[`docs/dev/changesets/2026-12-05-bounds-metrics-store.md`](../../../../docs/dev/changesets/2026-12-05-bounds-metrics-store.md).
