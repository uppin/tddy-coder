# Changeset: jailed tabs resolve their agent as the session user

**Date**: 2026-12-19
**Status**: 🚧 In Progress — stages [R] and [G] done; [W] wrap (delete the todo, ready the PR) still to do
**Type**: Bug Fix
**Follow-up to**: PR #1253 (`#supervised-rpi5` 5/5); spec: [2026-12-19-supervised-pty-spawn-jailed-tab-agent-resolution.md](../todo/2026-12-19-supervised-pty-spawn-jailed-tab-agent-resolution.md)

## Affected Packages

`tddy-agent-launch`

## State A → State B

| | |
|---|---|
| **A (today)** | `packages/tddy-agent-launch/src/tab_jail_launch.rs` resolves a jailed tab's session agent with the host `resolve_session_agent` (`session_agent_of_tab`, `tab_agent_of`), and `TabJailAgentPlanner::plan_on_route` (`tab_jail_agent.rs`) re-resolves host-side for the tab's argv. On a supervised host where `os_user != daemon_user`, a jailed tab therefore runs the daemon host's agent binary, not the session user's. |
| **B (planned)** | When supervised and cross-user, the agent is pre-resolved via `resolve_session_agent_for_user` / `HostCodingAgents::resolve_for_user` (async `command -v` through the session user's `RemoteShell`) before the synchronous grant lowering; host resolution is kept otherwise. |

## Failing test ([R])

`packages/tddy-agent-launch/tests/per_user_tab_jail_resolve.rs::a_jailed_agent_tab_on_a_supervised_host_resolves_its_agent_under_the_session_users_home` — hermetic: a `FixedCommandVShell` answers `/home/sessionuser/.local/bin/claude`, the daemon host's `claude` is a stub file, and the test asserts the planned tab argv runs the session user's binary.

No existing seam allows an assertion-level red: `session_agent_of_tab`/`tab_agent_of` are private synchronous methods on `LaunchSessions`, `TabJailAgentPlanner::plan_on_route` is synchronous and host-only, and `supervised_shell_for_user` reads a process-global backend plus the real NSS user database. The test therefore names the minimal new seam for [G] — `TabJailAgentPlanner::plan_on_route_for_user(launch, agent, route, os_user, user_shell)` — and is red at compile time until [G] adds it.

Guard (already green): `a_jailed_agent_tab_planned_without_a_user_shell_runs_the_host_resolved_binary` in `packages/tddy-agent-launch/src/tab_jail_agent/tests.rs` pins that planning without a user shell keeps the host-resolved binary.

## Planned green steps ([G])

1. ✅ Extract the synchronous core of `TabJailAgentPlanner::plan_on_route` over an already-resolved `HostAgent` (`plan_on_route_with_resolved`); add async `plan_on_route_for_user` that resolves via `HostCodingAgents::resolve_for_user` first.
2. ✅ `tab_jail_launch.rs::spawn_agent`: pre-resolve once with `resolve_session_agent_for_user(launch.os_user)` and feed that `HostAgent` into the planner's `plan_on_route_with_resolved` — no second resolution; `tab_route` and the closure/tool ids read the same pre-resolved agent.
3. ✅ `tab_jail_launch.rs::spawn_shell`: `session_agent_of_tab` is async via `resolve_session_agent_for_user`, so the shell tab's grants are lowered from the session user's agent.
4. Run the [R] test green plus the scoped suite: `./test -p tddy-agent-launch`.
5. At wrap, delete `docs/dev/todo/2026-12-19-supervised-pty-spawn-jailed-tab-agent-resolution.md`.
