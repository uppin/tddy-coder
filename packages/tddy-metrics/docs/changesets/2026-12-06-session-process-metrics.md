# 2026-12-06 — Any process by pid, and the tree under a set of roots

**Type:** Feature

`tddy_metrics::process_tree`: `read_process(pid)` reads one process — pid, ppid, command
(the kernel's short name), resident bytes, footprint bytes, own CPU time and the CPU time of the
children it has reaped; `ProcessTree::walk(roots)` walks every process descending from a set of
roots, roots included, each once, with `from_readings`, totals and `largest_by_footprint(n)`
(ties to the lower pid) for exact structural assertions. Footprint is the primary memory signal:
macOS `ri_phys_footprint` (Activity Monitor's Memory column), Linux `RssAnon` + `VmSwap` — RSS
alone under-reports compressed and swapped memory. Linux reads `/proc/<pid>/{stat,status,comm}`
and scans `/proc` once per walk for the parent map; macOS uses `proc_pid_rusage` (RUSAGE_INFO_V4),
`proc_pidinfo` and `proc_listchildpids`, with the rusage times converted from mach absolute units
through `process_stats`' `timebase_ratio` (now `pub(crate)`). A vanished pid is
`ErrorKind::NotFound`, an uninspectable one `PermissionDenied` — the contract the store's
per-session failure isolation is built on.
See [Resource history](../../../ft/daemon/daemon-settings.md#resource-history-metrics_store).
