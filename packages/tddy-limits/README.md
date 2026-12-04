# tddy-limits

Named, visible limits for the daemon's bounded resources, and the shared `Backoff` policy.

- `LimitRegistry::process()` — the registry production code registers into; `LimitRegistry::new()`
  for tests.
- `LimitRegistry::register(LimitSpec) -> LimitHandle` — kinds `Queue`, `Pool`, `Pending`, `Breaker`.
- `LimitHandle::{set_depth, enter, record_rejected, record_dropped, reading}`; dropping the last
  clone deregisters the limit.
- `LimitRegistry::readings()` — sampled by `tddy-metrics` (`tddy_limit_*` families) and the
  metrics store.
- `Backoff` — exponential, capped, optionally budgeted retry delays.
