# 2026-12-08 — A resume streams its progress to the Resume toast

**Type:** Feature · `#live-truth` 2/5, PR [#1181](https://github.com/uppin/tddy-coder/pull/1181)

`SessionHandler` gains `stream_resume_session` and `stream_ensure_project_home_session`, and
`DaemonSessionHost` serves them: the resume or ensure runs as a task reporting through the start's
`AttachmentProgressSink`, and the serving layer maps each sink event onto the stream's own event type
(`resume_event_of_start_event` / `ensure_event_of_start_event`) and ends the stream with the task's
unary result — or with the failure that ended the resume. The unary handlers are unchanged; they run
the same code with a discarding sink. The ensure's streamed twin refuses a peer-routed request with
`UNIMPLEMENTED`, because relaying it would carry the result but none of the progress.
