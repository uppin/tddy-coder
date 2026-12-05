# 2026-12-05 — The daemon opens the metrics store and runs its sampler

**Type:** Feature · PR [#1139](https://github.com/uppin/tddy-coder/pull/1139) (`#bounds` 7/13)

When `metrics_store.enabled`, `runtime::build` calls `tddy_metrics_store::daemon_store` under
the tddy data dir with the process `LimitRegistry` and a closure counting the session host's
`TaskRegistry` by state; the `Arc<MetricsStore>` travels on `DaemonRuntime::metrics_store` and
the sampler runs in `RuntimeTasks` (aborted with the rest on shutdown). Desktop inherits both
through the same `runtime::build`. A failed store open logs an error and leaves the handle
`None` — the daemon still starts. `DaemonMetrics` is built with
`with_limits(LimitRegistry::process())`. Cross-package entry:
[`docs/dev/changesets/2026-12-05-bounds-metrics-store.md`](../../../../docs/dev/changesets/2026-12-05-bounds-metrics-store.md).
