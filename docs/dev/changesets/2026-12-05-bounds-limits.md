# 2026-12-05 — Bounded resources register a named, visible limit; the QueryBranch lane is the first

**Type:** Feature · PR [#1131](https://github.com/uppin/tddy-coder/pull/1131) (`#bounds` 1/13, stack `limits` root)

A new crate, `tddy-limits`, gives every bounded resource in the daemon one way to say how full it
is: a `LimitRegistry` hands out `LimitHandle`s for named limits (`Queue`, `Pool`, `Pending`,
`Breaker`), each reporting capacity, depth, high-water mark, rejections and drops. Dropping the
last clone of a handle deregisters the limit; `LimitRegistry::process()` is the process-default
registry production code registers into, and tests build their own `LimitRegistry::new()`.
`DaemonMetrics::with_limits` serves a registry's readings at scrape time as the five
`tddy_limit_*` families labelled `limit` and `kind` (plus the limit's own labels), with
`tddy_limit_capacity` absent for a limit with no capacity. The crate also holds the shared
`Backoff` policy (exponential, capped with `saturating_mul`, optionally budgeted).

The QueryBranch blocking lane is the first adopter: it registers
`work_queue.query_branch_lane` (`Pool`, capacity `QUERY_BRANCH_PERMITS` = 4), counts permits in
use as depth through an `InFlight` guard held beside each permit, and counts every refusal as a
rejection. The lane's size, coalescing and refusal semantics are unchanged, and no daemon wiring
is added here — attaching the process registry in the daemon is the successor node's work.

Validation: `tddy-limits` 12/12, blocking-lane 5/5, `tddy-metrics` limit-family test green;
scoped clippy (`--no-deps -D warnings`) and rustfmt on touched files green. The pre-existing
macOS failure of `open_file_descriptors_are_sampled_at_scrape_time` (`/proc/self/fd` does not
exist there) is untouched and owned by the successor that fixes it. No code-issue record was
added or worsened; every touched file is under the 500-production-line budget.

Per-package accounts: [tddy-metrics](../../../packages/tddy-metrics/docs/changesets/2026-12-05-bounds-limits.md),
[tddy-daemon-rpc](../../../packages/tddy-daemon-rpc/docs/changesets/2026-12-05-bounds-limits.md).
Feature: [Prometheus metrics](../../ft/daemon/daemon-settings.md#prometheus-metrics).
