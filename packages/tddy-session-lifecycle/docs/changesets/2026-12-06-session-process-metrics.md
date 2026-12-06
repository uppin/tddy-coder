# 2026-12-06 — Which pids each live session's processes descend from

**Type:** Feature

`DaemonTerminalSessionStore::session_process_roots(tddy_data_dir)` answers, for each live local
session, the pids its processes descend from — the roots the metrics store's
`SessionProcessSource` walks: a PTY-run agent's main process, a tmux-run agent's start-verified
**pane** (never the tmux client), a tool session's process tab, a sandboxed session's runner,
plus every `bash` terminal of the session. A session whose `.session.yaml` names a `target:` is
left out — its agent runs on another machine. `tmux_pane_root(session_dir)` reads the pane pid
from `.session.yaml` and accepts it only when the process's start equals the pane start
`tabs.yaml` recorded at launch; otherwise it refuses with `PaneRootRefusal` (`NotRecorded`,
`Gone`, `Reused` with the two starts, or `Unreadable`), never runs tmux, and the session is
skipped with a warning naming the refusal.
See [Resource history](../../../ft/daemon/daemon-settings.md#resource-history-metrics_store).
