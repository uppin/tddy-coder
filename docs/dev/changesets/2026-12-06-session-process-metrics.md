# 2026-12-06 — Every live session's process tree is recorded

**Type:** Feature

The daemon's resource-history sampler now records, per live local session, the memory and CPU of
the processes that session runs: six series (`session_memory_footprint_bytes` primary,
`session_rss_bytes`, `session_cpu_seconds_total`, `session_process_count`, and the five largest
processes by footprint with `pid`/`ppid`/`command` labels), all `source=walk`. A
`metrics_store.session_processes` switch (default `true`) turns it off.

- `tddy-metrics`: `process_tree` — read any pid (pid, ppid, command, resident, footprint, own
  and reaped-children CPU) and walk a set of roots' descendants, on Linux from `/proc` and on
  macOS from libproc.
- `tddy-metrics-store`: `SessionProcessSource` and its six series; `SessionProcessMetrics::{Off,
  On}` and the new `daemon_store` parameter; per-session failure isolation.
- `tddy-session-lifecycle`: `session_process_roots` per live session (PTY main, start-verified
  tmux pane, process tab, sandbox runner, `bash` terminals; `target:` sessions excluded) and
  `tmux_pane_root` with its `PaneRootRefusal`.
- `tddy-daemon-kernel`: `MetricsStoreConfig.session_processes`.
- `tddy-daemon`: wiring only, mirroring `task_counts`.

Motivated by the 2026-12-06 frozen-Cursor post-mortem (#1167): the store had no per-child series,
and footprint, not RSS, is the number Activity Monitor shows. The cgroup reader is deferred with
the scope-creation work (todo 2026-11-09). Feature documentation:
[Daemon settings § Resource history](../../ft/daemon/daemon-settings.md#resource-history-metrics_store).
