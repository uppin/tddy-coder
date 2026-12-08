# 2026-12-08 — A resume streams its progress to the Resume toast

**Type:** Feature · `#live-truth` 2/5, PR [#1181](https://github.com/uppin/tddy-coder/pull/1181)

The stopped Agent tab's Resume runs the streamed resume: `useSessionAttachment.resumeSession` calls
`StreamResumeSession` and reports each event to its `onProgress` listener as it arrives, reading the
stream's one terminal result as the resume's reply. The toast folds the events into a step list
(`resumeProgressAfter` — a phase BEGIN appends its step running, its END marks it done, a remote call
becomes the last one — rendered by `ResumeProgressList`: each step's words in the order it began, a
check once done, the running step's elapsed seconds, the remote command in flight), and a failure
keeps the list with the step it stopped at still running, next to the error. The top bar's Resume runs
the same stream without a listener.
