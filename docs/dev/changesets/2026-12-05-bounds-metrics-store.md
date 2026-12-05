# 2026-12-05 — The daemon keeps a week of resource history in daily SQLite files

**Type:** Feature · PR [#1139](https://github.com/uppin/tddy-coder/pull/1139) (`#bounds` 7/13, stack `limits` position 2)

A new crate, `tddy-metrics-store`, keeps one SQLite file per UTC day under
`<tddy data dir>/metrics/`, deletes files past the retention (7 days by default), answers series
listings and range queries across files (with per-step aggregates and a `max_points` cap whose
answer says when it truncated), and runs a sampler every 60 s over four sources: the process
(resident memory, descriptors, threads, CPU time), tasks (tokio alive tasks and the daemon's
task registry by state), disk (the data-dir filesystem's free/total and the metrics dir's own
bytes) and limits (every `tddy-limits` reading as `tddy_limit_*` samples). A sample's own
timestamp picks its file, so the store never reads the clock and tests stay deterministic.
`tddy-metrics` gains the cross-platform process reader (`/proc` on Linux, `proc_pidinfo` and
`/dev/fd` on macOS) and reads `process_open_fds` through it — correct on macOS, where it was 0.
The daemon's `metrics_store:` config section (on by default, 60 s, 7 days, floors refused by
name) opens the store and runs the sampler as a runtime task, so Tddy Desktop's embedded daemon
records the same history.

Validation: `tddy-metrics-store` 14/14, `tddy-metrics`, `tddy-daemon-kernel` and `tddy-daemon`
scoped suites green; clippy `--no-deps --all-targets -D warnings` and `cargo fmt --check` clean
on the touched packages (the pre-existing macOS-only unused-import warning in
`tddy-session-activity` is untouched — the `use tddy_fs::Fs` there is Linux-only). The
file-length gate split `store.rs` (586 production lines at creation) engine-driven into
`store.rs` (428 total lines) plus `query.rs`; every statement accounted for after the move. No
code-issue record was added or worsened — the one analyzer lead (`MetricsSampler::run`, CRAP 20
at complexity 4) was verified by hand as a trivial loop, not a finding; the touched packages'
pre-existing records (`tddy-daemon` mount-host complexity, `tddy-daemon-kernel` privilege-drop)
are untouched by this diff.

Per-package accounts: [tddy-metrics-store](../../../packages/tddy-metrics-store/docs/changesets/2026-12-05-bounds-metrics-store.md),
[tddy-metrics](../../../packages/tddy-metrics/docs/changesets/2026-12-05-bounds-metrics-store.md),
[tddy-daemon-kernel](../../../packages/tddy-daemon-kernel/docs/changesets/2026-12-05-bounds-metrics-store.md),
[tddy-daemon](../../../packages/tddy-daemon/docs/changesets/2026-12-05-bounds-metrics-store.md).
Feature: [Resource history](../../ft/daemon/daemon-settings.md#resource-history-metrics_store).
