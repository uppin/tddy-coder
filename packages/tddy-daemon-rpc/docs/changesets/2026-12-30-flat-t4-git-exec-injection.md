# 2026-12-30 — The RPC families take their git from the host

**Type:** Refactor

- The handlers hold the contract's `GitResolver` in place of calling `tddy-git-exec`:
  `ProjectRpcHandler`, `WorkQueueRpcHandler` and `ExecToolRpcHandler` take it from
  `DaemonSessionHost::git()`, the project-home tools from `LaunchSessions`.
- `CodeNavigationServiceImpl::new` takes the resolver as its second argument; `tddy-daemon` supplies it.
- Git is resolved at each use, as before.
- Allowlist row `P462` (`tddy-daemon-rpc` -> `tddy-git-exec`) is cut; the Cargo and Bazel edges are gone.
- `user_session_spawn_guard` matches `.command()` in place of `git_command(` and lists the same six sites.

Node n39 of `#flat-t4` (#1611).
