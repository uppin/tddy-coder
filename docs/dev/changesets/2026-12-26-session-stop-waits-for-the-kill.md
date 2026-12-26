# 2026-12-26 — A session stop answers only once what it killed is gone

**Problem.** The `terminate_session` task (`tddy-agent-launch`) sent its SIGKILL and answered at once. A SIGKILL
returns before its target has exited, so the caller of a stop, a close or a delete was told "killed" while the
process could still be running. On CI (#1403, Bazel tests shard 1/4)
`terminate_kills_an_agent_that_ignores_sigterm_once_the_grace_has_passed` failed with "the stop answered while the
agent was still running". It passed 20 of 20 runs on the development host before the fix.

**Fix.** After each of its three kill paths (grace expiry, cancel, cancel during the capture) the task waits until
what the kill reaches is gone: the agent (its pid with its recorded start), the other members of the group the agent
leads where the kill reaches that group, or a tool session's process tab. A zombie counts as gone
(`live_process_start` and `group_has_live_member` in `tddy-cli-sessions`). The wait is bounded at half of
`STOP_ANSWER_SLACK` (5 s); what still runs then is named on the task's line log and in a warning, and the outcome is
unchanged.

**Tests.** `packages/tddy-agent-launch/tests/termination_waits_for_exit.rs` makes the kill land late without
depending on load: a supervised target whose supervisor cannot be reached, so the test delivers the SIGKILL itself,
and a process tab whose holder reports the child's end when the test says. All six failed before the fix. The test
helpers `process_exists` and `a_process_is_alive` (`tddy-session-lifecycle`) no longer count a zombie as running,
which `kill(pid, 0)` does.
