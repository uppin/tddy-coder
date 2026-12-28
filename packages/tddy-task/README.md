# tddy-task

The daemon's background-task registry: task handles, status lifecycle, output channels, cancellation,
and — for tasks that ask for them — a bounded line log, labels and a persistent store for kept tasks.

## Quick Start

### Development
```bash
scripts/bazel-run.sh build //packages/tddy-task:all
```

### Testing
```bash
./test -p tddy-task
```

## Architecture

`TaskRegistry` spawns `TaskBody` implementations, tracks their status over `watch` channels, applies
the retention policy (5-minute TTL and a 200-task cap for ordinary terminal tasks; 24 hours outside
the cap for kept tasks, which are written to a `TaskStore` and restored by the next registry), and
escalates cancellation to child processes. A task exposes byte output through `TaskChannel`s and —
when spawned with a line log — a `TaskLog` of stdout/stderr/info lines that `LoggedProcess` streams
into live. All file I/O goes through the `tddy-fs` port.

The values a caller can use without the registry — `TaskStatus` and the child-exit channel
(`ChildExit`, `ExitSender`/`ExitReceiver`, `exit_channel`) — live in the crate's `:api`
(`api/`, crate `tddy_task_api`), and the idle tracker in the library part `idle/`
(`tddy-task-idle`); both are re-exported here at their old paths. `tddy-spawn` and
`tddy-session-actions` depend on the `:api`, `tddy-daemon-kernel` and `tddy-worktree-service` on
`tddy-task-idle`.

## Documentation

### Product Requirements (What)
- [Long-running background tasks](../../docs/ft/daemon/background-tasks.md) - the task model and its RPC surface

### Technical Implementation (How)
- [The task line log, labels and the kept-task store](./docs/task-log.md) - the log, logged processes, labels, retention and the store
- [Terminal capture](./docs/terminal-capture.md) - the PTY channels' capture/replay machinery
- [Changesets](./docs/changesets/) - Applied changeset history

## Related Packages
- [tddy-daemon-sandbox](../tddy-daemon-sandbox/README.md) — serves `tasks.TaskService` over this registry
- [tddy-fs](../tddy-fs/README.md) — the file-system port the store writes through
- [tddy-task-idle](./idle/README.md) — the idle tracker as its own library part
