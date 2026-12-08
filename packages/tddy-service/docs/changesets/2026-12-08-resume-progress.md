# 2026-12-08 — A resume streams its progress to the Resume toast

**Type:** Feature · `#live-truth` 2/5, PR [#1181](https://github.com/uppin/tddy-coder/pull/1181)

`session.proto` gains the streaming twins `StreamResumeSession` and
`StreamEnsureProjectHomeSession`: each carries the same progress vocabulary as a streamed start
(`StartPhase`, `StartKeepAlive`, `StartRemoteCall`, `StartRemoteCallActivity`) in
`ResumeSessionEvent` / `EnsureProjectHomeSessionEvent`, ending with exactly one `result` equal to the
unary call's answer. `ResumeMode` (`RESUME_MODE_RESUME`, `RESUME_MODE_REATTACH_ONLY`) rides on the
streamed resume's request, and `StartPhase.Step` gains `STEP_REATTACH` and `STEP_SESSION_FILES`. The
wire contract is in [start-session-phases.md](../start-session-phases.md#the-streamed-resume-and-ensure).
