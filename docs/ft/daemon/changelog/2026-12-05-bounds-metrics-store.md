# 2026-12-05 — The daemon keeps a week of resource history

Every daemon — Tddy Desktop's embedded one included — samples itself every minute into a daily
SQLite file under `<tddy data dir>/metrics/` and keeps a week of them: process resident memory,
open descriptors, threads and CPU time, task counts, disk space and every registered limit. A
`metrics_store:` section turns it off or changes the interval and retention. On macOS,
`process_open_fds` on the Prometheus endpoint reports the real descriptor count instead of 0.
See [Resource history](../daemon-settings.md#resource-history-metrics_store).
