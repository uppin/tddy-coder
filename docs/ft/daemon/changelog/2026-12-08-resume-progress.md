# 2026-12-08 — A resume streams its progress to the Resume toast

**Type:** Feature · `#live-truth` 2/5, PR [#1181](https://github.com/uppin/tddy-coder/pull/1181)

`StreamResumeSession` and `StreamEnsureProjectHomeSession` stream the resume's and the ensure's slow
steps as they run — the tmux probe (`REATTACH`), placing the session's files (`SESSION_FILES`), the
agent launch (`AGENT`), the home worktree's fast-forward (`STEP_WORKTREE`) — every remote command on a
target, and keep-alives, ending with the unary call's answer.
`RESUME_MODE_REATTACH_ONLY` re-attaches a living tmux session and refuses anything else with
`FAILED_PRECONDITION`, never relaunching the agent. The web's Resume toast over a stopped session's
Agent tab lists the steps as the daemon reports them and keeps the error, and the step it stopped at,
on a failure.

- [Session terminal tabs](../../web/session-terminal-tabs.md) — [Stopped sessions](../../web/session-terminal-tabs.md#stopped-sessions), the toast's step list.
- [Claude CLI session](../claude-cli-session.md) — [The resume's progress, streamed](../claude-cli-session.md#the-resumes-progress-streamed), and the re-attach-only mode.

A streamed ensure is answered by the daemon the request names; a peer-routed one is refused rather
than relayed. A sandboxed or tool-session resume reports nothing yet.
