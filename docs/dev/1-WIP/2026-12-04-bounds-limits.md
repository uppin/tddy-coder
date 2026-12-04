# Changeset: bounded resources register a named, visible limit; the QueryBranch lane is the first

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — new crate plus two consuming crates (tddy-metrics, tddy-daemon-rpc), concurrent counters read while written, process-default registry with test isolation
**Streak**: `#bounds` 1/14 — `feature/bounds/limits`
**PR**: #1131 — https://github.com/uppin/tddy-coder/pull/1131
**Streak PRs**: n1 #1131 · n2 #1133 · n3 #1134 · n4 #1135 · n5 #1136 · n6 #1137 · n7 #1138 · n8 #1139 · n9 #1140 · n10 #1141 · n11 #1142 · n12 #1143 · n13 #1144 · n14 #1145

## Initial Discovery

[2026-12-04-bounds-limits-initial-discovery.md](./2026-12-04-bounds-limits-initial-discovery.md) — Exploration 2 (tddy-metrics, background tasks, queue candidates) and Exploration 3 § Gap 6 (the blocking lane) are the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md](../todo/2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md) | **⚠ DURING — recorded, not fixed here.** This node only makes the lane's saturation visible; batching / server cache / push stay open (operator, 2026-12-04). n6 (standalone) fixes the web pacing. |
| `packages/tddy-daemon-rpc/docs/code-issues/` | No directory: the crate has not been analysed. Not run here; `blocking_lane.rs` gains ~20 lines. |
| `packages/tddy-metrics/docs/code-issues/` | No directory (crate is 260 lines). |

## Affected Packages

- **tddy-limits** (new): `README.md` — the registry, limit kinds, `Backoff`
- **tddy-metrics**: [README.md](../../../packages/tddy-metrics/) — `tddy_limit_*` families; `DaemonMetrics::with_limits`
- **tddy-daemon-rpc**: `src/work_queue/blocking_lane.rs` — the lane registers its limit
- Root `Cargo.toml` — workspace member `packages/tddy-limits`

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-limits.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-limits.md)
- [docs/ft/daemon/daemon-settings.md](../../ft/daemon/daemon-settings.md) § Prometheus metrics

## Summary

A new crate, `tddy-limits`, gives every bounded resource in the daemon one way to say how full it is: a
`LimitRegistry` hands out `LimitHandle`s for named limits (`Queue`, `Pool`, `Pending`, `Breaker`), each
reporting capacity, depth, high-water mark, rejections and drops. `DaemonMetrics` serves a registry's
readings as five `tddy_limit_*` families. The crate also holds the shared `Backoff` policy. The
QueryBranch blocking lane is the first adopter.

## Background

The 2026-12-04 Desktop memory incident could not be measured: no queue, pool or pending map in the daemon
reports its depth, and the crates that own them (`tddy-rpc`, `tddy-livekit`, `tddy-remote-shell`,
`tddy-daemon-livekit`) have no handle on `DaemonMetrics`. The operator chose (2026-12-04) a tiny registry
crate over threading `DaemonMetrics` into each crate. Seven separate backoff implementations exist
(Exploration 1 § existing backoff utilities); later nodes adopt `Backoff` where they touch one.

## Responsibility

- `tddy_limits::LimitRegistry` — `new()`, `process()` (the process-default instance), `register(LimitSpec) -> LimitHandle`, `readings() -> Vec<LimitReading>`.
- `tddy_limits::{LimitSpec, LimitKind, LimitHandle, LimitReading, InFlight}` — `LimitHandle::{set_depth, enter (-> InFlight guard), record_rejected, record_dropped, reading}`; dropping the last handle deregisters the limit.
- `tddy_limits::Backoff` — `new(initial, max)`, `with_factor`, `with_budget(attempts)`, `next_delay() -> Option<Duration>`, `reset()`, `attempts()`.
- `tddy_metrics::DaemonMetrics::with_limits(LimitRegistry)` and the five families `tddy_limit_capacity`, `tddy_limit_depth`, `tddy_limit_high_water`, `tddy_limit_rejected_total`, `tddy_limit_dropped_total`, labelled `limit` (+ the spec's labels).
- The QueryBranch lane's limit `work_queue.query_branch_lane` (`Pool`, capacity `QUERY_BRANCH_PERMITS`).

## Boundaries

- No metrics store (n8), no other adopter (n9–n12 register their own limits), no web change (n6).
- Does not change the lane's size, coalescing or refusal semantics.
- Does not replace any existing backoff implementation; later nodes adopt `Backoff` only where they already edit the code.

## Placement

**Streak:** `#bounds` — n1 of 14
**Unit:** stack `limits` — position 1 of 9 (**n1** · n2 · n8 · n9 · n10 · n11 · n12 · n13 · n14)
**Base:** `master`
**Why stacked:** stack root — n8, n9, n10, n11, n12 and n14 consume `LimitRegistry` / `LimitHandle` / `Backoff`.

## Dependencies

None — stack root. Every surface below is this PR's to create.

## Draft PR contract

The first push of this PR publishes the whole `tddy_limits` surface listed under Responsibility, with
`// TODO(limits): implement` bodies, `DaemonMetrics::with_limits` (accepting and holding the registry, not
yet serving it), the lane's `LimitHandle` field, and the failing tests below. The branch builds and lints
clean on that surface so n2 and n8 can be cut on it.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — every test uses this node's own registry and an in-process lane.
**Concurrent with:** n2, n3, n4, n5, n6, n7
**Blocks:** n8, n9, n10, n11, n12 (their limit assertions read this registry).

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] `tddy-limits` crate with registry, handles, readings, `Backoff`, `tests/fs_port.rs`
- [ ] `/metrics` serves registered limits
- [ ] QueryBranch lane registers its limit
- [ ] `docs/ft/daemon/daemon-settings.md` lists the families (at wrap)

## Technical Changes

### State A

- `packages/tddy-metrics/src/lib.rs` (260 lines): `DaemonMetrics` with seven families, no notion of limits; constructed only when `metrics:` is configured (`tddy-daemon/src/runtime/build_context.rs:102-105`).
- `packages/tddy-daemon-rpc/src/work_queue/blocking_lane.rs`: one `tokio::Semaphore` of `QUERY_BRANCH_PERMITS = 4` (`:130`) shared by four lanes (`:141-150`); `try_acquire_owned`; refusal at `:66-73` logs a warn and returns `Status::unavailable`. Nothing counts refusals or reports permits in use.
- No crate reports queue/pool depth anywhere (Exploration 2 § queue candidates).

### State B

- `tddy-limits` exists; `LimitRegistry::process()` is what production code registers into; tests construct `LimitRegistry::new()` and inject it.
- `/metrics` (when a registry is attached) carries `tddy_limit_*{limit="work_queue.query_branch_lane"}`.
- The lane's handle reads permits in use as depth and every refusal as a rejection.

### Delta

- **tddy-limits** (new): `src/lib.rs`, `src/registry.rs`, `src/backoff.rs`; `tests/limit_registry.rs`, `tests/backoff.rs`, `tests/fs_port.rs`.
- **tddy-metrics**: `with_limits`, encoding of the families from `readings()` at scrape time; `tests/endpoint.rs` gains a test.
- **tddy-daemon-rpc**: `BlockingLanes` takes a `LimitHandle` (from `LimitRegistry::process()` in production, injected in tests); `blocking_lane_unit_tests.rs` gains tests.
- **Root `Cargo.toml`**: member.

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Do the steps in order; after each, run the
named tests. Every surface below already exists with a `// TODO(limits): implement` body — fill the
bodies, do not rename or re-shape anything. Build tight: `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`, and run cargo through `./dev`.

1. **`LimitState` counters** — `packages/tddy-limits/src/registry.rs`. Give `LimitState` four
   `AtomicU64` fields beside `spec`: `depth`, `high_water`, `rejected`, `dropped`. Use
   `Ordering::Relaxed` for counters; update `high_water` with `fetch_max` after every depth increase
   (`enter`, `set_depth`).
2. **`LimitRegistry::register`** — push `Arc::downgrade(&state)` into `self.limits` (already a
   `Mutex<Vec<Weak<LimitState>>>`) and return the handle holding the `Arc`.
3. **`LimitRegistry::readings`** — lock, `retain` only `Weak`s that still upgrade (this is how a dropped
   handle deregisters), map each upgraded state to a `LimitReading` (same mapping as `reading`), and
   return them sorted by `(name, labels)` so output is stable.
4. **`LimitHandle`** — `set_depth` stores and `fetch_max`es; `enter` does `fetch_add(1)` + `fetch_max`
   and returns `InFlight`; `record_rejected` / `record_dropped` `fetch_add(1)`; `reading` reads all four.
   `InFlight::drop` does `fetch_sub(1)` (saturating: use `fetch_update` with `checked_sub`, never wrap).
   → `./dev cargo test -p tddy-limits --test limit_registry`
5. **`Backoff`** — `packages/tddy-limits/src/backoff.rs`. Keep a `next: Duration` field (start =
   `initial`). `next_delay`: if `budget == Some(b)` and `attempts >= b` → `None`; else return the current
   `next`, then set `next = min(next * factor, max)` and `attempts += 1`. `reset`: `attempts = 0`,
   `next = initial`. Use `Duration::saturating_mul`. → `./dev cargo test -p tddy-limits --test backoff`
6. **`/metrics` families** — `packages/tddy-metrics/src/lib.rs`, in `encode()`. The registry is
   built once in `new`, so limits are read at scrape time: build five `Family<LimitLabels, Gauge>` in a
   *fresh* `prometheus_client::registry::Registry` inside `encode` (or register families in `new` and
   `clear()` + refill them in `encode`), named `tddy_limit_capacity`, `tddy_limit_depth`,
   `tddy_limit_high_water`, `tddy_limit_rejected_total`, `tddy_limit_dropped_total`. `LimitLabels` =
   `limit` + `kind` + the spec's labels (use `Vec<(String, String)>` as the label set — it implements
   `EncodeLabelSet`). Skip `tddy_limit_capacity` for a limit without a capacity. Append the encoded text
   of the limit families to the existing buffer. → `./dev cargo test -p tddy-metrics --test endpoint
   registered_limits_are_served_as_limit_families`
7. **Lane adoption** — `packages/tddy-daemon-rpc/src/work_queue/blocking_lane.rs`. In
   `join_or_start`: on a refused `try_acquire_owned`, call `self.limit.record_rejected()` before
   returning the `Unavailable`. After acquiring, take `let in_flight = self.limit.enter();` and move it
   into the `spawn_blocking` closure next to `permit`, dropping both when the job ends. Remove the
   `#[expect(dead_code, …)]` on the `limit` field (clippy will then tell you if it is still unused).
   → `./dev cargo test -p tddy-daemon-rpc --lib blocking_lane`
8. **Production wiring** — nothing more: `QueryBranchLanes::new()` (called from
   `packages/tddy-daemon-rpc/src/work_queue.rs:90`) already registers into `LimitRegistry::process()`.
   The daemon attaching the process registry to `DaemonMetrics` is **n8's** (#1139) — do not add it here.
9. **Gates** — `./dev cargo clippy --no-deps -p tddy-limits -p tddy-metrics -p tddy-daemon-rpc --all-targets
   -- -D warnings` (`--no-deps`: `tddy-session-activity` has a pre-existing unused-import warning on
   master), `./dev cargo fmt`, `./test -p tddy-limits -p tddy-metrics -p tddy-daemon-rpc`.

Do **not**: add limits anywhere else (n8–n12 register their own), change the lane's size or refusal
text, or touch `open_file_descriptors_are_sampled_at_scrape_time` (n8 fixes it).

## Implementation Milestones

- [ ] Registry + handle + readings with unit tests
- [ ] `Backoff` with unit tests
- [ ] `/metrics` export
- [ ] Lane adoption

## Testing Plan

Unit/integration level only: the registry is pure in-process state; the export is tested through the
existing `MetricsServer` test harness (`tests/endpoint.rs`); the lane through `blocking_lane_unit_tests.rs`'s
in-process lanes. No LiveKit, no daemon process.

## Acceptance Tests

**tddy-limits** — `packages/tddy-limits/tests/limit_registry.rs`
- `a_registered_limit_reads_its_capacity_depth_and_counters` — register `Pool` cap 4, enter twice, reject once, drop once → reading 4/2/2/1/1.
- `the_high_water_mark_keeps_the_deepest_depth_seen`
- `dropping_the_last_handle_removes_the_limit_from_the_readings`
- `two_registries_never_see_each_others_limits`
- `an_in_flight_guard_lowers_the_depth_when_dropped`

**tddy-limits** — `packages/tddy-limits/tests/backoff.rs`
- `backoff_doubles_from_its_initial_delay_up_to_its_cap`
- `a_reset_backoff_starts_again_from_its_initial_delay`
- `a_budgeted_backoff_is_exhausted_after_its_attempts`

**tddy-metrics** — `packages/tddy-metrics/tests/endpoint.rs`
- `registered_limits_are_served_as_limit_families` — scrape shows all five families with `limit="…"` and the reading's values.

**tddy-daemon-rpc** — `packages/tddy-daemon-rpc/src/work_queue/blocking_lane_unit_tests.rs`
- `a_refused_query_counts_as_a_rejection_on_the_lane_limit`
- `the_lane_limit_reads_the_permits_in_use`

## Technical Debt & Production Readiness

- **Pre-existing failure (not this node's):** `packages/tddy-metrics/tests/endpoint.rs`
  `open_file_descriptors_are_sampled_at_scrape_time` fails on macOS on master (`/proc/self/fd` does not
  exist there). n8 (#1139) fixes it; it stays red here.
- **Pre-existing lint:** `tddy-session-activity/src/session_deletion.rs:10` unused import fails
  `-D warnings` for any crate depending on it unless clippy runs with `--no-deps`.
- **Link revision (6h):** none — the contract confirmed n1 has no dependency and its consumers (n8–n12)
  need exactly `LimitRegistry`, `LimitSpec`, `LimitKind`, `LimitHandle`, `InFlight`, `LimitReading`, `Backoff`.

## Refactoring Needed

### From /validate-changes

_(none yet)_

### From /validate-tests

_(none yet)_

### From /validate-prod-ready

_(none yet)_

### From /analyze-clean-code

_(none yet)_

## Validation Results

### /validate-changes

_(not run)_

### /validate-tests

_(not run)_

### /validate-prod-ready

_(not run)_

### /analyze-clean-code

_(not run)_

## Decisions & Trade-offs

- **Dependents:** 5 direct (n8–n12), 7 transitive (n13, n14 through n8) — why n1 leads wave 1.
- **Process-default registry, injectable in tests** (operator, 2026-12-04): deep crates cannot be handed `DaemonMetrics`; a process registry is the `log`-facade shape. Tests never use `process()` for assertions.
- **Readings are pulled, not pushed**: `/metrics` and the store (n8) read `readings()` at their own cadence; handles only touch atomics.
- **Five families with a `limit` label** rather than one family per limit, so the label set stays the only thing that grows.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-limits-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-limits`, `./test -p tddy-metrics`, `./test -p tddy-daemon-rpc`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-limits -- -D warnings`, `cargo clippy -p tddy-metrics -- -D warnings`, `cargo clippy -p tddy-daemon-rpc -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
