# 2026-12-05 — Cross-platform process reader; `process_open_fds` correct on macOS

**Type:** Feature · PR [#1139](https://github.com/uppin/tddy-coder/pull/1139) (`#bounds` 7/13)

`process_stats::ProcessStats::sample()` reads this process's resident bytes, open descriptors,
threads and CPU seconds: on Linux from `/proc/self/{statm,status,stat,fd}`, on macOS from
`libc::proc_pidinfo(PROC_PIDTASKINFO)` (CPU ticks converted with `mach_timebase_info`) and
`/dev/fd`. `count_open_fds` reads through it, so `process_open_fds` — previously 0 on macOS,
where `/proc` does not exist — reports the real count; the endpoint acceptance test that failed
on macOS passes. Cross-package entry:
[`docs/dev/changesets/2026-12-05-bounds-metrics-store.md`](../../../../docs/dev/changesets/2026-12-05-bounds-metrics-store.md).
