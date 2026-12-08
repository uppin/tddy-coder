# 2026-12-08 — A resume streams its progress to the Resume toast

**Type:** Feature · `#live-truth` 2/5, PR [#1181](https://github.com/uppin/tddy-coder/pull/1181)

`StreamResumeSession` is the streaming twin of `ResumeSession`: the same resume, with each slow step
reported as it runs — the tmux probe (`REATTACH`), placing the session's files (`SESSION_FILES`) and
launching the agent (`AGENT`) as `StartPhase` begin/end pairs, every command the resume runs on its
target as `remote_call`, and keep-alives while a launch runs — then exactly one result equal to the
unary call's answer. A resume of a session whose tmux session lives re-attaches and reports only the
re-attach step; one whose tmux session is gone reports the files and the agent.
`RESUME_MODE_REATTACH_ONLY` re-attaches a living tmux session and refuses anything else with
`FAILED_PRECONDITION` naming why — it never relaunches the agent, not even when the tmux session dies
between the resume's two probes. `StreamEnsureProjectHomeSession` is the ensure's twin: the home
worktree's fast-forward as `STEP_WORKTREE`, then the resume's own steps, then the `resumed` outcome.
The unary calls keep their answers and run the same code with a discarding sink.

The web's Resume toast over a stopped session's Agent tab lists the steps as the daemon reports them:
each step's words in the order it began, a check once done, the running step's elapsed seconds and the
remote command in flight. A failure keeps the list with the step it stopped at still running, next to
the error.

- `tddy-service`: the two streaming RPCs and their event messages, `ResumeMode`
  (`RESUME_MODE_RESUME`, `RESUME_MODE_REATTACH_ONLY`), and the `StartPhase.Step` values
  `STEP_REATTACH` and `STEP_SESSION_FILES`.
- `tddy-agent-launch`: the resume and ensure-home paths take the start's `AttachmentProgressSink`
  (`discarding()` on the unary paths, so their behaviour is unchanged); the resume probes its tmux
  once, early, and decides both the re-attach-only refusal and which steps get phases from that one
  probe; a target resume's shell is wrapped in `RecordedShell`, so its commands are reported the way
  a start's are.
- `tddy-session-lifecycle`: the two streaming handlers — the resume or ensure runs as a task
  reporting through the sink, and the serving layer maps the sink's events onto the stream's own
  event type and ends the stream with the task's unary result.
- `tddy-ui-web`: `Toast` renders a progress node under its message.
- `tddy-session-web`: the stopped Agent tab's Resume runs the streamed resume and folds its events
  into the toast's step list (`resumeProgressAfter`, `ResumeProgressList`).

A streamed ensure is answered by the daemon the request names: a peer-routed request is refused with
`UNIMPLEMENTED`, because relaying it would carry the result but none of the progress it exists to
report. A sandboxed or tool-session resume reports nothing yet
(`2026-12-08-sandboxed-and-tool-resumes-report-no-stream-progress`). The visible half of
`2026-11-22-coder-target-resume-shows-no-progress` is resolved here and the entry is narrowed to its
batching half.

Per-package records: [tddy-service](../../../packages/tddy-service/docs/changesets/2026-12-08-resume-progress.md) ·
[tddy-agent-launch](../../../packages/tddy-agent-launch/docs/changesets/2026-12-08-resume-progress.md) ·
[tddy-session-lifecycle](../../../packages/tddy-session-lifecycle/docs/changesets/2026-12-08-resume-progress.md) ·
[tddy-ui-web](../../../packages/tddy-ui-web/docs/changesets/2026-12-08-resume-progress.md) ·
[tddy-session-web](../../../packages/tddy-session-web/docs/changesets/2026-12-08-resume-progress.md) ·
[tddy-tool-engine](../../../packages/tddy-tool-engine/docs/changesets/2026-12-08-resume-progress.md) ·
[tddy-tools-cli](../../../packages/tddy-tools-cli/docs/changesets/2026-12-08-resume-progress.md) ·
[tddy-client-web](../../../packages/tddy-client-web/docs/changesets/2026-12-08-resume-progress.md).
