# 2026-12-19 — Jailed tab launches resolve the agent on the host, not as the session user (#1253)

**Category:** Follow-up from `#supervised-rpi5` 5/5 (#1253)
**Source:** Operator decision at PR #1253 [F] (2026-12-19) — follow-up PR, not #1253
**Status:** Open — follow-up PR after #1253 lands

PR #1253 added `HostCodingAgents::resolve_for_user` and wired it into the
per-launch call sites, so supervised CLI starts/resumes resolve the agent
binary under the session user's `$HOME/.local/bin` / `spawn_path_extra`.
One launch path deliberately did not move:

| Site | Current behaviour | Gap |
|---|---|---|
| `packages/tddy-agent-launch/src/tab_jail_launch.rs` | Resolves the session agent with the host `resolve_session_agent` (`packages/tddy-agent-launch/src/harness_from_spec.rs`) | Jailed tab launches get the daemon host's agent binary, not the session user's |

**Why not in #1253:** the jailed-tab grant computation that consumes the
resolved agent is synchronous. Resolving as the session user goes through
`RemoteShell` (`command -v` as `os_user`), which is async, so this path
needs a sync→async change through the grant-computation call chain. The
operator ruled that a follow-up PR at #1253's [F] stage rather than scope
growth inside the stack tip.

**What would close it:** convert the jailed-tab grant computation to
async (or pre-resolve the agent before entering the sync section),
resolve via `resolve_session_agent_for_user` when supervised and
`os_user != daemon_user`, keep host resolution otherwise, add hermetic
coverage in `tab_jail_launch_tests.rs`, and note the one-line pointer in
PR #1253's body (already present) can be dropped. Then delete this entry
at that wrap.
