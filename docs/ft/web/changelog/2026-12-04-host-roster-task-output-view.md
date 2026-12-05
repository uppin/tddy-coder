# 2026-12-04 — A task's output view follows its log live, pages back and jumps to the tail

A task's log channel now opens in **TaskLogView**: the last lines first, then each new line as it
arrives. **Load earlier** prepends the previous page without losing the reader's place, stderr
lines are marked apart from stdout, and the end state reads **exited 0**, **failed:
\<message\>** or **cancelled**. Scrolling up pauses the follow and shows **Jump to latest**,
which resumes it. The on-screen window holds at most 5 000 lines; anything older stays one Load
earlier away. Other (PTY/byte) channels keep their terminal view.

See [Background tasks § Web UI](../daemon/background-tasks.md#web-ui).
