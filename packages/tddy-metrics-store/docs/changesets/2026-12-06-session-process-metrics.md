# 2026-12-06 — Per-session process series from a process-tree walk

**Type:** Feature

`SessionProcessSource` walks every live session's process tree on each tick and records six
series labelled `session` and `source=walk`: `session_memory_footprint_bytes` (primary — macOS
`ri_phys_footprint`, Linux `RssAnon` + `VmSwap`), `session_rss_bytes`,
`session_cpu_seconds_total` (counter, reaped children included), `session_process_count`, and
`session_process_footprint_bytes` / `session_process_rss_bytes` for the
`TOP_PROCESSES_PER_SESSION` (5) largest processes by footprint, labelled additionally `pid`,
`ppid` and `command`. The walk comes from `tddy_metrics::ProcessTree`. A session whose tree
cannot be walked records nothing that tick and is logged — never a partial number — while the
other sessions are still recorded. `daemon_store` takes one new parameter,
`SessionProcessMetrics`: `Off` adds no source, `On(roots_provider)` adds this one and asks the
provider once per tick. The existing call sites pass `Off`.
See [Resource history](../../../ft/daemon/daemon-settings.md#resource-history-metrics_store).
