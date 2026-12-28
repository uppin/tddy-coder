# 2026-12-28 — Put OS users, paths and privilege behind ports (`#flat-ports` 10/16)

**Type:** Refactor

PR #1481, the second node of the `kernel` stack (p2 kernel-config → **p10 kernel-users** → p16 kernel-peers). No behaviour change: the flat-dependency guard is the acceptance test, and every test keeps its assertions.

## What changed

- **The kernel api gains the `UserDirs` port** (`tddy-daemon-kernel/api/user_dirs.rs`): the per-user tddy-data-root path layout — `sessions_base_for_user`, `projects_path_for_user`, `repos_base_for_user` — with the kernel's `user_paths::OsUserDirs` as its real resolver, built and injected by the daemon wiring. `tddy-app-debug` and `tddy-worktree-service` hold the port instead of calling the kernel's path functions. The `NoHeldSessions` null holder moved beside the `HeldSessions` port in the api; `tddy-worktree-service` constructs it as its default.
- **A `tddy-daemon-kernel-privilege` library part** (`packages/tddy-daemon-kernel/privilege/`): the whole "becoming another OS user" surface that is stateless — the passwd/group account resolvers (`resolve_target_account`, `resolve_pty_os_user`, `EffectiveIdentity::current`, `home_dir_for_user`), the privilege-drop planners, and the environment and `PATH` a child impersonating a user runs with (the per-user `~/.tddy/config.yaml` read, `merge_spawn_child_path`, the program lookup, tool-path anchoring). The kernel re-exports every name, so callers whose kernel rows stay this tranche changed nothing.
- **The run-as-user machinery returned to `tddy-spawn`**, its owner: `spawn_as_user`'s run entry points (`run_capture_as_user`, `run_output_as_user`, `start_output_as_user`), `pre_exec_stages`, and `toolchain` with the config-to-toolchain mapping. `tddy-daemon-rpc` and the rest resolve them through `tddy_spawn::spawner::…` as before.
- **The LiveKit identity builders take the daemon's routing id as a parameter** (`livekit_spawn_daemon_instance_id`, `livekit_creds_from_config`): the callers that own the config (agent-launch, session-lifecycle, telegram-control, the daemon wiring) hand the id in.
- **Allowlist rows cut** (P40, P60, P343, P361, P403 — `tddy-app-debug`, `tddy-cli-sessions`, `tddy-spawn`, `tddy-terminal-rpc`, `tddy-worktree-service` → `tddy-daemon-kernel`), each with its `MAY_STAY` line; the edges died in production and tests, and `guard_test` passes without them. Fakes live in each caller's own tests (a test may implement an api trait).

## Acceptance

`guard_test` was red on the contract commit naming each deleted row's edge, and is green with the rows deleted; `lines_test` stayed green; every test of `bazel/acceptance/flat-ports-kernel-users.txt` passes.

## Notes

- The kernel's `daemon_identity` stays kernel-side for p16 to deliver as a value.
- `ProcessAsUser` was not built: its only planned consumer was `tddy-cli-sessions`' `run_output_as_user`, and the run machinery returned to `tddy-spawn`, whose deep edge the crate already holds.
- The nested privilege crate is registered in the root `BUILD.bazel`'s `//:workspace-cargo-files`.
