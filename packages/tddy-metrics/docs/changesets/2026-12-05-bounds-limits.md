# 2026-12-05 — Registered limits served as `tddy_limit_*` families

**Type:** Feature · PR [#1131](https://github.com/uppin/tddy-coder/pull/1131) (`#bounds` 1/13)

`DaemonMetrics::with_limits(LimitRegistry)` attaches a limit registry; `encode()` then reads
`readings()` at scrape time and appends five families — `tddy_limit_capacity` (skipped for a
limit with no capacity), `tddy_limit_depth`, `tddy_limit_high_water`,
`tddy_limit_rejected_total`, `tddy_limit_dropped_total` — labelled `limit` and `kind` plus the
limit's own labels, built in a fresh registry on every scrape so dropped limits disappear.
Covered by `registered_limits_are_served_as_limit_families`. Cross-package entry:
[`docs/dev/changesets/2026-12-05-bounds-limits.md`](../../../../docs/dev/changesets/2026-12-05-bounds-limits.md).
