# 2027-01-02 — A worktree's size growth during a session is unseen until the session ends

**Category:** Deferred from `#queue-truth` 10/12
**Source:** `worktree-link` changeset (PR #1706)

The queue is event-driven, so an item's worktree is read when its session starts living or ends, when the
worktree service removes, cleans or restores a checkout, and once at daemon start. Nothing changes during a
session that a worktree event announces, so a worktree that grows while its session works (build outputs, a
`target/` directory) shows its size from when the session started until the session ends.

**Why deferred:** there is no event for "the directory grew". A periodic read was refused: the size is a full
directory walk of up to tens of GiB, and the queue takes no timer (`QueuePrSync` has none).

**What would close it:** a signal the disk walk can hang off — for example the build tool announcing an
output directory's size, or the host roster's disk reading crossing a threshold — read on that event rather
than on a schedule.
