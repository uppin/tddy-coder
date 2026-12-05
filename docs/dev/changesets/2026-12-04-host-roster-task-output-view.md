# 2026-12-04 — A task's output view follows its log live, pages back and jumps to the tail

**Type:** Feature

The second node of the `#host-roster` streak ([#1121](https://github.com/uppin/tddy-coder/pull/1121)):
the roster node (n10) mounts this view for a running start/stop.

- **tddy-workspace-web** — `TaskLogView` (`src/tasks/TaskLogView.tsx`) with its `useTaskLog` hook
  (`src/tasks/useTaskLog.ts`): opens at the tail with `ReadTaskOutput{tail}`, follows live lines
  with `WatchTask{channelId: "log", fromOffset: nextOffset}`, pages earlier windows with
  `ReadTaskOutput{fromOffset, limit}` while keeping the reader's place, marks stderr lines
  (`data-stream`), shows the end state (`exited N`, `failed: <message>`, `cancelled`), stops
  following while scrolled up with a Jump to latest return, and holds at most `maxLines`
  (default 5 000) lines in the DOM with `hasEarlier` staying true. `TaskOutputPane` renders the
  view for `CHANNEL_KIND_LOG` and `TaskChannelOutput` otherwise. The root-cause fix in green:
  an absent `daemonInstanceId` resolves the selected daemon (`useDaemonClient`) instead of opening
  an addressed client for no instance. Acceptance suites:
  `TaskLogViewAcceptance.cy.tsx` (6/6), `TaskOutputPaneLogChannel.cy.tsx` (2/2); the package's
  unit tests pass 75/75.
- **tddy-storybook** — `TaskLogLines.stories.tsx`: running, finished ok, failed with stderr, empty
  and long log, rendered by `storiesRender.test.tsx`.

Decisions worth finding later: a bounded 5 000-line window (a multi-hour Coder build log must not
grow the page without bound; earlier lines stay one Load earlier away); the view lives in
`tddy-workspace-web` next to the existing task UI so the roster (n10) imports it rather than
duplicating it. No proto or daemon change — n1's `ReadTaskOutput` / `WatchTask{from_offset}`
surface is consumed as shipped. The streak's successor is the roster node (n10).
