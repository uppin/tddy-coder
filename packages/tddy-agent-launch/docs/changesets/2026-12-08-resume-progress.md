# 2026-12-08 — A resume streams its progress to the Resume toast

**Type:** Feature · `#live-truth` 2/5, PR [#1181](https://github.com/uppin/tddy-coder/pull/1181)

The CLI-harness resume and the ensure-home take the start's `AttachmentProgressSink`
(`ResumeReporting` bundles the sink and the resume's `ResumeMode`; the unary paths pass
`discarding()`, so their behaviour is unchanged). The resume probes its recorded tmux session once,
early — `the_recorded_tmux_agent_state` / `TmuxAgentState` — and decides both the re-attach-only
refusal (`the_reattach_only_refusal`: a `REATTACH_ONLY` resume re-attaches a living tmux session and
refuses a gone one, an exited agent or an unresolvable target with `FAILED_PRECONDITION`, never
relaunching) and which steps get phases from that one probe: a re-attached agent reports only
`REATTACH` begin/end; a relaunched one reports `SESSION_FILES` and `AGENT` around the files and the
launch, with keep-alives while the launch runs (`start_keepalive`). A target resume's shell is wrapped
in `cli_session_worktree::recorded_by`, so every command it runs there is reported as a start's are.
`HarnessRun::resume` carries `reattach_only`, so the tmux launch refuses a session that died between
the resume's two probes instead of starting afresh. The ensure reports `STEP_WORKTREE` around the home
worktree's fast-forward, then hands the same sink to the resume.
