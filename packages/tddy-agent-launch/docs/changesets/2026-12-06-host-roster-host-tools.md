# 2026-12-06 — The project-home prompt works the hosts roster

**Type:** Feature

The `tddy-agent-launch` half of `#host-roster` 9/10 ([#1128](https://github.com/uppin/tddy-coder/pull/1128)):
the project-home prompt's tool paragraphs gain the hosts-roster one — `ListHosts` (reachability,
power, scheduled shutdown, supported operations, running task, free disk), `AddHost`/`RemoveHost`,
`StartHost`/`StopHost` (follow the answered task with `WaitForTask`), and
`ScheduleHostShutdown` (`extend_by_ms`, `at_unix_ms` or `cancel: true`) — with the guidance to stop
what was started once its work is done, and that an operation a host does not support is refused
with the reason.
