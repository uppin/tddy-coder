# 2027-01-02 — Readiness holds: the evaluator, the `limits.*` signals and the refresher

**Type:** Feature

`rules/readiness_holds.rs` (`evaluate_readiness`, `hold_signals`, `hold_texts`, `set_limits`),
`state_sync/limits.rs` (`ReadinessHoldsSync`, `HoldsRefreshedAfterLifecycle`) and the `HoldFactsSource` and
`HoldsRefresh` ports in `api/state_sync.rs` (`#queue-truth` 6/12). See [architecture.md](../architecture.md).
