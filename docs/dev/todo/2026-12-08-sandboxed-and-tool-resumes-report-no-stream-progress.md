# 2026-12-08 — A sandboxed or tool-session resume reports no progress over `StreamResumeSession`

**Category:** Future enhancement (found by `feature/live-truth/resume-progress`, #1181)
**Source:** `packages/tddy-agent-launch/src/svc_resume_session.rs` (the sandboxed and tool-session branches of `resume_session_reporting_to`)

`StreamResumeSession` streams the CLI-harness resume's steps — the tmux probe, the session files,
the agent launch, every remote call on a target. The other two resume branches report nothing while
they run: a sandboxed session's jail is relaunched from its spec, and a `tddy_coder` tool session is
respawned, and neither is wired to the progress sink. Both streams still work — they simply stay
quiet until the result event.

**Why deferred:** #1181's acceptance covers the CLI-harness resume (host tmux, PTY and target); the
sandboxed jail relaunch and the tool spawn have their own step shapes nobody has specified yet, and
phases emitted without tests would guess at them.

**What would close it:** name the steps a sandboxed jail relaunch and a tool-session respawn report
(`StartPhase` steps or a replacement), emit them through the same sink, and cover them with the
same stand-in-target acceptance style the CLI-harness resume got.
