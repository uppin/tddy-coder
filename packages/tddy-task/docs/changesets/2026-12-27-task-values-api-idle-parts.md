# 2026-12-27 — tddy-task's values and idle tracker reach their callers through parts

**Type:** Refactor

`tddy-task` gained two targets of their own flat-dependency classes, and the four deep modules that
used only two of its surfaces now depend on those instead of the whole crate — cutting the four
allowlist rows `P549`, `P515`, `P457`, `P577` (#1457, `#flat-api` 2/9). Behaviour is unchanged; every
existing test keeps its assertions.

- `api/` — the crate's `:api` (`tddy_task_api`): `TaskStatus` (with `is_terminal`) and the
  child-exit channel (`ChildExit`, `ExitSender`, `ExitReceiver`, `HolderGone`, `exit_channel`). The
  child-exit channel's tests stay in `src/child_exit.rs`, proven against the re-export — an `:api`
  target is a `rust_library` alone and carries no test target. The crate re-exports the interface at
  the old paths, so `pub use tddy_task::ChildExit` keeps resolving.
- `idle/` — the new library part `tddy-task-idle` (row in `crates.json`): `IdleTimeoutTracker`, a
  clock-driven value with no I/O. It keeps a `Mutex<Instant>`, which an interface may not — that is
  why it is a library and not part of the `:api`. `tddy-task` re-exports it at its old path.
- `tddy-spawn` and `tddy-session-actions` depend on the `:api`; `tddy-daemon-kernel` and
  `tddy-worktree-service` depend on `tddy-task-idle`. The values the four edges do not need —
  `TaskId`, `ChannelKind`, `TaskLabels`, `Retention`, `TaskFilter`, `TaskState`,
  `TaskRegistryEvent`, the log/grep values, `CaptureChunk`, `ScreenSnapshot` — stay in the
  implementation (`TaskRegistryEvent` cannot move while it carries `Arc<TaskHandle>`) and follow
  with the rows they unblock (tranche 3).
