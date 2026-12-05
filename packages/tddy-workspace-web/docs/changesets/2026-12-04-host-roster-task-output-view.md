# 2026-12-04 — A task's output view follows its log live, pages back and jumps to the tail

**Type:** Feature

`useTaskLog` (`src/tasks/useTaskLog.ts`) owns the log-channel follow: an initial
`ReadTaskOutput{tail: pageSize}` read, a `WatchTask{channelId: "log", fromOffset: nextOffset}`
follow that appends live lines and drops the oldest past `maxLines` (default 5 000, `hasEarlier`
staying true), `loadEarlier()` reading `ReadTaskOutput{fromOffset: max(first − pageSize, 0),
limit}` and prepending without moving the reader, and the terminal status event becoming the end
state (`exited N`, `failed: <message>`, `cancelled`). An abandoned stream is stopped by a
per-subscription token — the LiveKit transport ignores `AbortSignal`, so the view stops rendering
a stream it left rather than relying on the abort. An absent `daemonInstanceId` resolves the
selected daemon (`useDaemonClient`); only a present one opens an addressed client
(`useDaemonClientFor`) — the root-cause fix in green.

`TaskLogView` (`src/tasks/TaskLogView.tsx`) renders the hook's lines over the `task-log-view`
scrolling element (test ids `task-log-line-<offset>`, `task-log-load-earlier`,
`task-log-jump-latest`, `task-log-end-state`): stderr lines marked (`data-stream`), Load earlier
above the first line, Jump to latest while scrolled away. `TaskOutputPane` renders the view when
the effective channel's kind is `CHANNEL_KIND_LOG` and `TaskChannelOutput` otherwise, so PTY/byte
channels keep their terminal view.

Acceptance suites (in-memory RPC backend, no `cy.intercept`): `TaskLogViewAcceptance.cy.tsx`
(6/6 — tail open with live follow, page earlier, stderr marking, exited 0, failure message,
stop-on-scroll-up with resume-on-jump) and `TaskOutputPaneLogChannel.cy.tsx` (2/2 — log channel
shows the view, PTY channel keeps the terminal as a regression guard).

Full record: [`docs/dev/changesets/2026-12-04-host-roster-task-output-view.md`](../../../../docs/dev/changesets/2026-12-04-host-roster-task-output-view.md).
