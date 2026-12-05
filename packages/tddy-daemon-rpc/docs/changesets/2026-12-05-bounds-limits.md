# 2026-12-05 — The QueryBranch lane registers its limit

**Type:** Feature · PR [#1131](https://github.com/uppin/tddy-coder/pull/1131) (`#bounds` 1/13)

The QueryBranch blocking lane's shared permits are reported as the limit
`work_queue.query_branch_lane` (`Pool`, capacity 4) in the process limit registry
(`QueryBranchLanes::with_limits` injects a registry in tests). A refused
`try_acquire_owned` counts a rejection; an `InFlight` guard held beside each permit counts
permits in use as depth until the job ends. Lane size, coalescing and refusal semantics are
unchanged. Covered by `a_refused_query_counts_as_a_rejection_on_the_lane_limit` and
`the_lane_limit_reads_the_permits_in_use`. Cross-package entry:
[`docs/dev/changesets/2026-12-05-bounds-limits.md`](../../../../docs/dev/changesets/2026-12-05-bounds-limits.md).
