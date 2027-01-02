# 2027-01-02 — A cancelled start says when it could not be undone

**Type:** Fix

A start that was cancelled and still created its session has that session removed again. When the removal
failed, what the caller read depended on timing: if the start's deadline noticed the cancel first, the
failure was only logged and the start read as cancelled, with its session and worktree still there. If the
start finished first, the caller got the failure.

- `StartDeadline::run` takes an undo that can fail, and a cancelled start ends with that failure:
  `start cancelled, but its session … could not be removed: …`. It is listed as failed.
- A start that overran its deadline still answers `DEADLINE_EXCEEDED`, and its failed undo is logged.
- The test that found this failed now and then: its daemon could never remove a worktree, and the
  test passed only when the failure was swallowed. It now runs on a daemon that can, and the one that cannot
  has a test of its own.

Reference: [module-layout.md](../module-layout.md).
