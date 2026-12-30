# The Tasks port

How callers spawn, watch and cancel background tasks without naming the registry that keeps them.

## The port

`Tasks` is the trait over the task registry. A caller holds an `Arc<dyn Tasks>` and gets
`spawn_with(Box<dyn TaskBody>, TaskSpec)`, `get` / `get_by_str`, `list`, `list_matching`,
`cancel_task`, `subscribe_list`, `list_and_subscribe`, `register` and `create_terminal_task`;
`TasksFactory::new_tasks()` hands a run that starts its own a fresh registry. The trait, the
`TaskBody` trait, the port's vocabulary (`TaskFilter`, `TaskState`, `TaskRegistryEvent`) and the
in-memory fake (`MemTasks`) live in the contract part `tddy-task/contract` (crate
`tddy-task-contract`), which owns the trait its fake implements — the `tddy-fs-contract` pattern.

The stateful types the port deals in — `TaskHandle`, `TaskContext`, `TaskChannel`, `TaskLog`,
`TaskStatus` and the child-exit channel (`ExitSender` / `ExitReceiver`) —
hold mutexes and shared state, so they are a library part, `tddy-task/handle` (crate
`tddy-task-handle`): a library may not depend on an interface. The terminal capture, its text grid
and its recording are a second library part, `tddy-task/terminal` (crate `tddy-task-terminal`).

`TaskHandle` publishes every status change with `send_replace`, so the status watch is correct even
when no receiver exists at the moment of the change.

The crate's `:api` (`api/`) re-exports both at their old paths, so a crate that only reports or
waits on a task depends on the interface and names neither the contract nor the registry.

## The implementation and its wiring

`TaskRegistry` (in `tddy-task` itself) implements `Tasks` in `src/registry_port.rs`, beside the
inherent registry it delegates to. The wiring crates build the registry and inject it:
`tddy-daemon` and `tddy-sandbox-app` hand `Arc<dyn Tasks>` to `LspRegistry`,
`tddy-tools-cli` passes a `TaskRegistryFactory` to a cold restructure
run, and `tddy-index-daemon` builds its `LspRegistry` over one. The LSP chain — `tddy-lsp`,
`tddy-code-restructuring`, `tddy-zed-extensions` — holds the port, never the
registry (`tddy-lsp-executor` sees neither: it is handed the running servers): a restructure run takes an `Arc<dyn TasksFactory>` parameter, and every test that
spawns language servers runs against `MemTasks`.

The crates that run terminals hold the port too: `tddy-pty`, `tddy-terminal-rpc`,
`tddy-tool-engine`, `tddy-cli-sessions`, `tddy-coder` and `tddy-vm` take `&dyn Tasks`,
`Arc<dyn Tasks>` or an `Arc<dyn TasksFactory>` from their caller.

So do the crates that report on, list or cancel tasks: `tddy-daemon-rpc` (task and host tools),
`tddy-host-service` (`HostLifecycle::start` / `stop`), `tddy-host-roster` (roster and activity
publisher), `tddy-model-registry` (model chats' tool calls) and `tddy-session-split` (worktree
indexing) take the port, and `tddy-daemon` passes its registry in. `tddy-agent-launch`,
`tddy-daemon-sandbox` and `tddy-session-lifecycle` hold it too; the session host takes the
registry of its `CliSessionManager`. A program run as a task goes through the `LoggedProcesses`
port, which `tddy-daemon` fills with `OsLoggedProcesses`.

`Tasks::forget` removes a task and, for a kept task, its stored record. The jailed tool runner of
`tddy-sandbox-runner` takes an `Arc<dyn TasksFactory>`, which the program in its `whole/` part
fills with `TaskRegistryFactory`.

A suite that needs the registry's own behaviour lives in a wiring-tests part, as
`tddy-tool-engine/whole/wiring-tests` does for the retention cap and its eviction.

A test may use the real registry only in a package that already holds it, such as a
wiring-tests part. `tddy-index-daemon`'s suites run against
`MemTasks`, and only the program in its `whole/` part builds the registry.

## Related

- [The task line log, labels and the kept-task store](./task-log.md) — the log and the store behind `spawn_with`
- [Terminal capture](./terminal-capture.md) — the capture machinery that lives in the handle part
- [tddy-task-contract](../contract/README.md) — the port's traits and the fake
- [tddy-task-handle](../handle/README.md) — the stateful task values
