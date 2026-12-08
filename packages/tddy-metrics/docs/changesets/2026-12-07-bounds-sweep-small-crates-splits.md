# 2026-12-07 — `lib.rs` 717 ➜ 435 production lines

**Type:** Refactor

The `#bounds` sweep split `src/lib.rs` into two engine moves. The label/samples group — the seven
`*Labels` structs with their `LabelPairs` impls, `RpcDurationBuckets`, the `LabelPairs` trait,
`Counted<L>` and `SeenGauge<L>` — moved into `labels.rs` (212 lines); the limits group —
`limit_labels`, `gauge_value`, the `LimitLabels` alias, `register_limit_family`, `LimitFamilies`
with its impl, and `encode_limits` — into `limits.rs` (99 lines). All moved items are private to
the crate and every caller stayed in `lib.rs`, so the engine re-pointed them and widened the
helpers to `pub(crate)`; `labels::LabelPairs` was widened by hand (marked in place) because the
engine left the bounding trait private under now-`pub(crate)` impls, which `clippy -D warnings`
rejects as `private_bounds`. `DaemonMetrics`, `MetricsServer`, `count_open_fds` and the
`process_stats`/`process_tree` modules stay in `lib.rs`. Behaviour unchanged: 24 tests green
before and after, scoped clippy and rustfmt clean, every moved statement accounted for.
Cross-package entry:
[`docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md`](../../../../docs/dev/changesets/2026-12-07-bounds-sweep-small-crates-splits.md).
