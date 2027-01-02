# 2027-01-02 — A Coder-target session's worktree is not recorded on its item

**Category:** Deferred from `#queue-truth` 10/12
**Source:** `worktree-link` changeset (PR #1706)

An item records the worktree its session works in — size on disk and cleanup state — from this daemon's own
disk and git. A Coder-target session's worktree lives on its target, reached only through a `RemoteShell`;
`QueueSyncHost`'s worktree facts source skips such a session (`target_session_in`), so its item shows no
worktree and no `worktree.state`. Reading it here as a local path would report it *removed*, which is wrong.

**Why deferred:** the size and loss reads over a target's shell exist (`read_target_worktree_loss`,
`target_worktree_stats`) but each is a round trip of several seconds to a Coder target, and a record that is
slow and sometimes unreachable needs the outbox-and-retry treatment `target-sync` (5/12) gives item state.
That is a node of its own.

**What would close it:** a `WorktreeFactsSource` over the target's shell for target sessions, read on the same
events (session living or ending, the worktree service's remove / clean / restore), written with an
unreachable target showing as such rather than as `removed`.
