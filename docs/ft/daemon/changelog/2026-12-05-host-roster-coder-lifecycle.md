# 2026-12-05 — A Coder workspace host advertises its lifecycle and starts or stops as a task

- Hosts advertise an optional **lifecycle**: the operations they support (start, stop, and
  the scheduled-shutdown set / extend / cancel), a power state (running, stopped, starting,
  stopping, failed, unknown) and the scheduled shutdown time when there is one. The schedule
  operations are unsupported until a later node serves them.
- A **Coder workspace** host supports start and stop. Its state is read over REST (build
  status and transition, `deadline`, `ttl_ms`); start and stop run `coder start` /
  `coder stop -y` as kept, `host`-labelled tasks with the build log streaming into the
  task's line log, answering the task id and the daemon that holds it.
- `HostService` serves `GetHostLifecycle`, `StartHost` and `StopHost`, routed to the host's
  parent daemon; a refused operation names the reason. A daemon host and an SSH host
  advertise no lifecycle operation.

(#1122, `#host-roster` 3/10)
