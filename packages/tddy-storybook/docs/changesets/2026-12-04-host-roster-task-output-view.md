# 2026-12-04 — TaskLogLines stories: running, finished, failed, empty, long

**Type:** Feature

`TaskLogLines.stories.tsx` covers the task output view's states against the props-only
presentational log: running (lines still arriving), finished ok (`exited 0`), failed with stderr
(the failure message beside marked stderr lines), empty (no lines yet), and a long log (the
bounded window with Load earlier). Every story renders in `storiesRender.test.tsx`.

Product: [Background tasks § Web UI](../../../../docs/ft/daemon/background-tasks.md#web-ui).
