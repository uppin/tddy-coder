# 2026-12-05 — `metrics_store:` daemon config section

**Type:** Feature · PR [#1139](https://github.com/uppin/tddy-coder/pull/1139) (`#bounds` 7/13)

`DaemonConfig::metrics_store` (`MetricsStoreConfig`): `enabled` (default true),
`sample_interval_secs` (default 60) and `retention_days` (default 7), independent of the
`metrics:` listener section. `validate` refuses an interval below 10 s and a retention of 0,
naming `metrics_store.sample_interval_secs` / `metrics_store.retention_days`; unknown keys are
refused. Cross-package entry:
[`docs/dev/changesets/2026-12-05-bounds-metrics-store.md`](../../../../docs/dev/changesets/2026-12-05-bounds-metrics-store.md).
