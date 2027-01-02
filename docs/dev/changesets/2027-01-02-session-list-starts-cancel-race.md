# 2027-01-02 — A cancelled start's list test no longer depends on when the cancel is seen

`session_list_starts_acceptance::a_cancelled_start_stays_listed_as_cancelled_until_dismissed` failed about
one run in forty. A start cancelled while held at its worktree cut is undone by deleting the session it made.
When the start's own task saw the cancel before the start returned, the undo's failure was not reported; when
the start returned first, it was, and the suite's host had been given no worktree operations, so the start was
listed failed instead of cancelled.

The suite moved to `tddy-session-lifecycle-whole-worktree-tests`, which may name `tddy-worktree-service`, and its
host is given `GitHostWorktrees`, as the daemon's is. No product code changed and no test was renamed.
