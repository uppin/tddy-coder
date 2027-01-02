# 2027-01-02 — A cancelled start says when it could not be undone

**Type:** Fix

A start that was cancelled and still created its session has that session removed again. When the removal
failed, what the caller read depended on timing: if the start's deadline noticed the cancel first, the
failure was only logged and the start read as cancelled, with its session and worktree still there. If the
start finished first, the caller got the failure.

- `StartDeadline::run` takes an undo that can fail, and a cancelled start ends with that failure:
  `start cancelled, but its session … could not be removed: …`. It is listed as failed.
- A start that overran its deadline still answers `DEADLINE_EXCEEDED`, and its failed undo is logged.
- A daemon that cannot remove a worktree has a test of its own, in `session_list_starts_acceptance`: its
  cancelled start is listed as failed, whichever of the two saw the cancel first.

Reference: [module-layout.md](../module-layout.md).
