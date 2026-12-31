# tddy-metrics-store

The daemon's resource history. One SQLite file per UTC day under `<tddy data dir>/metrics/`
(`YYYY-MM-DD.sqlite`), files past the retention deleted, series listing and range queries across files
with per-step aggregates (`avg`, `min`, `max`, `last`, `rate` for counters). `MetricsSampler` runs
`SampleSource`s on an interval: process (resident memory, descriptors, threads, CPU time), tasks, disk,
and every `tddy-limits` limit. `daemon_store` assembles the daemon's store and sampler.

`api/` holds the series and query values and the `MetricHistory` port (`list_series`, `query`), which is
all a reader of the history names; `MetricsStore` implements it.
