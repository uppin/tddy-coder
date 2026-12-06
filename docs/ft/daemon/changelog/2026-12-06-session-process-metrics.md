# 2026-12-06 — Every live session's process tree in the resource history

Each tick of the resource-history sampler now records, **per live local session**, the memory and
CPU of the processes that session runs — the agent and everything it started: shells, builds,
tests, language servers. Six series per session, labelled `session=<session id>` and `source=walk`:
`session_memory_footprint_bytes` (the primary memory signal — macOS `ri_phys_footprint`, Linux
`RssAnon` + `VmSwap`; RSS alone under-reports compressed and swapped memory, per the 2026-12-06
frozen-Cursor post-mortem), `session_rss_bytes`, `session_cpu_seconds_total` (the live processes'
user + system time plus the time of children they already reaped), `session_process_count`, and
the five largest processes by footprint as `session_process_footprint_bytes` /
`session_process_rss_bytes`, each labelled additionally `pid`, `ppid` and `command`, so the
hierarchy behind a number reads back. Sessions whose agent runs on another machine are not
sampled; a session whose root has exited or whose tree cannot be read records nothing that tick
and is logged, never a partial number.

A session's roots are its agent plus its own shell terminals: a PTY-run agent's main process; a
tmux-run agent's **pane** process, read from `.session.yaml` `pid` and accepted only when its
start matches the one `tabs.yaml` recorded at launch (a reused pid is never trusted); a tool
session's process-tab pid; a sandboxed session's runner pid; and every `bash` terminal. A switch,
`metrics_store.session_processes` (default `true`), walks no tree and asks the session host for
nothing when set to `false`.

Known limit: a process that double-forks out of the tree (a build-server daemon) is not counted;
making a session's cgroup scope its metrics root is the follow-up recorded on todo 2026-11-09.
Documented in [Daemon settings § Resource history](../daemon-settings.md#resource-history-metrics_store);
read back through the existing `ListMetricSeries` / `QueryMetric` tools.
