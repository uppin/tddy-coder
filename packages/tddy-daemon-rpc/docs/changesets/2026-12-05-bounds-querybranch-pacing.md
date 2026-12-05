# 2026-12-05 — A refused `QueryBranch` leg fails the query instead of answering empty

**Type:** Fix · **PR:** #1137 (`#bounds` 5/13)

`degrade_unless_refused` (`src/work_queue/branch_reads.rs`) governs the worktree and remote legs
of `QueryBranch`: a leg the blocking lane refuses (`Unavailable`) fails the whole query as
`Unavailable`, because an empty leg for a branch nobody looked at is painted as "no worktree" or
"no remote". Any other leg error (a timeout, a git error) still degrades that leg alone to its
empty value, and a failed PR lookup still degrades only the `pr` leg. Unit tests (3) pin the
refused-worktree, refused-remote and timed-out cases.

Cross-package account: [docs/dev/changesets/2026-12-05-bounds-querybranch-pacing.md](../../../../docs/dev/changesets/2026-12-05-bounds-querybranch-pacing.md).
