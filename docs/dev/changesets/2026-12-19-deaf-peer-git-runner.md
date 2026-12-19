# 2026-12-19 — Daemon git network operations run off the async workers, time out and never prompt (#deaf-peer 1/5, PR #1257)

**Type:** Bug fix · **Packages:** `tddy-git`, `tddy-daemon-kernel`, `tddy-core`,
`tddy-session-worktree`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-daemon`, `tddy-desktop`

A locked GitHub SSH key froze three tokio workers for 10+ hours: `git fetch` ran with a
blocking `Command::output()` directly on an async worker, ssh opened `/dev/tty` to ask for the
passphrase, and nothing bounded the wait. `ResolveWorkItemBase` timed out at every caller, and a
tokio abort cannot land in a task stuck in a blocking syscall, so the RPC participant's peer
teardown hung behind it.

- **One bounded runner** (`tddy_git::remote_process`): `remote_git_command`,
  `run_bounded_remote_git` (+ `run_bounded_remote_git_within`), `set_git_network_timeout` /
  `git_network_timeout`, `DEFAULT_GIT_NETWORK_TIMEOUT` (300 s). Batch-mode ssh on **every**
  path (ambient included), `setsid` in `pre_exec`, null stdin, `GIT_TERMINAL_PROMPT=0`, kill of
  the child's process group at the bound. Every remote operation in `remote.rs` (fetches,
  pushes, `resolve_default_integration_base_ref*`) goes through it; `remote.rs` net −5 lines.
- **Configurable bound, default 300 s**: `GitConfig::network_timeout_secs` +
  `network_timeout()` (clamped to ≥ 1 s), applied once at daemon and desktop startup beside
  `set_git_ssh_command`.
- **Off the workers**: `resolve_chain_base_ref_off_worker` (new module,
  `tokio::task::spawn_blocking`); `ResolveWorkItemBase` and the start path's local stack-parent
  resolution await it instead of blocking an async worker.

Deferred: other crates' raw remote git (`tddy-worktree-service`, `tddy-session-sync`,
`tddy-workflow-recipes`) still bypasses the runner
(`docs/dev/todo/2026-12-19-deaf-peer-git-runner-other-crates-raw-remote-git.md`); the
work-queue's own fetches are n5.

Code issues at wrap: every open record in the touched packages names code this node did
not touch (`work_queue_tools.rs`, `privilege_drop.rs`, `worktree.rs` setup fns, mount-host,
`svc-*` complexity notes, …) — all stay open unchanged. The one new record is
`packages/tddy-git/docs/code-issues/oversized-file-remote.md` (`remote.rs` 630 production
lines, 1.26× over budget; this node shrank it by a net 5 lines — alert-only, no split per
operator DEFER).
