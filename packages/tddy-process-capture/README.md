# tddy-process-capture

Captures a process before it is killed: its root in depth, its tree shallowly, bounded, into one
directory with a `summary.json`.

- **Root, macOS:** `sample <pid> 3`, `footprint <pid>`, `vmmap --summary <pid>`.
- **Root, Linux:** `/proc/<pid>/{status,stat,wchan,stack}` and each thread's `stat`, `wchan` and `stack`.
- **Tree:** one `ps -o pid,ppid,stat,wchan,rss,etime,command` line per process.

Each tool has its own timeout and the whole capture has a budget. A tool that fails or times out
is recorded in the summary, and never makes the capture fail.

`api/` holds what a caller names: the `AgentCapturer` port and the request, report and trigger values.
`OsCapturer`, the implementation over the OS's own tools, is in the crate itself; the daemon hands it to
the session host (`DaemonSessionHost::with_agent_capturer`), and a host given none refuses every capture.

Used by the daemon's `terminate_session` task, which captures an agent still running when its
stop grace runs out, before it SIGKILLs it (`#hard-stop` 2/5).

Shipped: [2026-12-11 — A frozen agent is captured before it is killed](../../docs/ft/daemon/changelog/2026-12-11-hard-stop-freeze-capture.md)
