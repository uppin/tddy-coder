# 2026-12-27 — tddy-task's values and idle tracker reach their callers through parts

**Type:** Refactor

Four deep modules depended on the whole of `tddy-task` for two small surfaces: `tddy-spawn` and
`tddy-session-actions` for `TaskStatus` and the child-exit channel, `tddy-daemon-kernel` and
`tddy-worktree-service` for `IdleTimeoutTracker`. The parts those callers need now live in targets
of their own classes, and the four allowlist edges (`P549`, `P515`, `P457`, `P577`) are cut —
`tddy-task`'s fan-in from other deep modules' production edges goes 29 → 25, 491 → 487 `P` rows
([flat-dependencies.md](../guides/flat-dependencies.md) § Metrics). Behaviour is unchanged; every
existing test keeps its assertions.

- `tddy-task/api` — the crate's `:api` (`tddy_task_api`): `TaskStatus` (with `is_terminal`) and the
  child-exit channel (`ChildExit`, `ExitSender`, `ExitReceiver`, `HolderGone`, `exit_channel`). The
  child-exit channel's tests stay with `tddy-task` (`src/child_exit.rs` holds them against the
  re-export): an `:api` target is a `rust_library` alone and carries no test target. `tddy-task`
  re-exports the interface at the old paths, so `pub use tddy_task::ChildExit` keeps resolving.
- `tddy-task/idle` — the new library part `tddy-task-idle` (row in `crates.json`):
  `IdleTimeoutTracker`, a clock-driven value with no I/O. It keeps a `Mutex<Instant>`, which an
  interface may not — that is why it is a library and not part of the `:api`. `tddy-task` re-exports
  it at its old path; `relay_idle` keeps `crate::relay_idle::IdleTimeoutTracker`.
- `tddy-spawn` and `tddy-session-actions` depend on `//packages/tddy-task/api` and name
  `tddy_task_api::…` directly; `tddy-daemon-kernel` and `tddy-worktree-service` depend on
  `tddy-task-idle`. Neither manifest gains a new workspace crate beyond the idle part.
- `tools/flat-dependencies`: rows `P549`, `P515`, `P457`, `P577` deleted from `allowlist.json` and
  their `MAY_STAY` lines from `guard_test.py` (numbers never reused); `crates.json` gains the
  `tddy-task/idle` library row; `guard_test` passes without the rows.
- `bazel/acceptance/flat-api-task-values.txt` — this node's acceptance list (the touched crates'
  suites plus the guard and lines tests; the four nonhermetic worktree-service targets carry
  `nonhermetic-test` directives with their capability tags).
- Values the four edges do not need — `TaskId`, `ChannelKind`, `TaskLabels`, `Retention`,
  `TaskFilter`, `TaskState`, `TaskRegistryEvent`, the log/grep values, `CaptureChunk`,
  `ScreenSnapshot` — stay in the implementation and follow with the rows they unblock (tranche 3).
  `TaskRegistryEvent` cannot move while it carries `Arc<TaskHandle>`, which keeps state.
