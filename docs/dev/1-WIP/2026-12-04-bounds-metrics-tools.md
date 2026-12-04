# Changeset: orchestrators list and query the daemon's recorded metrics

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — four crates (tool-engine, daemon-rpc, session-lifecycle, daemon) for one tool family; tool contract (JSON schema) is a public surface; three hard-coded offered-tool lists
**Streak**: `#bounds` 13/14 — `feature/bounds/metrics-tools`

## Initial Discovery

[2026-12-04-bounds-metrics-tools-initial-discovery.md](./2026-12-04-bounds-metrics-tools-initial-discovery.md) — Exploration 2 § Orchestrator tools (the #1097 automations example) is the State A source.

## Affected Packages

- **tddy-tool-engine**: `src/metrics_tools.rs` (new), `src/lib.rs`, `src/project_home_catalogue.rs`, `src/read_only.rs` (tests list)
- **tddy-daemon-rpc**: `src/exec_tool/project_home/metrics.rs` (new), `src/exec_tool/project_home.rs` (dispatch), `src/exec_tool.rs`
- **tddy-session-lifecycle**: `src/connection_service/svc_metrics_store_wiring.rs` (new)
- **tddy-daemon**: `src/runtime/mount.rs` (hand the store to the host)
- **tddy-tools**: `src/exec_tool_admission.rs` (tests list)
- **tddy-agent-launch**: `src/project_home_prompt.md` (two lines)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-metrics-tools.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-metrics-tools.md)
- [docs/ft/daemon/project-concept.md](../../ft/daemon/project-concept.md)

## Summary

Two read-only tools for orchestrator (project-home) sessions: `ListMetricSeries { from?, to?, prefix? }`
and `QueryMetric { series, labels?, from, to?, step_secs?, aggregate? }`, answered from the daemon's
`MetricsStore` (n8) through `ExecToolService` — no new RPC. Times are RFC 3339 or relative (`-2h`);
aggregates `avg` (default), `min`, `max`, `last`, `rate` (counters only); answers are capped at 1,000 points.

## Background

Operator (2026-12-04): orchestrators must be able to read the recorded history when diagnosing the next
incident; offered to orchestrators only. A project-home tool needs a tool-engine definition and port, a
daemon port implementation and wiring (#1097 pattern), not a proto change.

## Responsibility

- `tddy_tool_engine::metrics_tools::{LIST_METRIC_SERIES, QUERY_METRIC, metrics_tool_defs, is_metrics_tool, MetricsToolPort, execute_metrics_tool}`; argument parsing (relative times, aggregates) and refusals.
- `impl MetricsToolPort for DaemonProjectHome` over `MetricsStore`.
- `DaemonSessionHost::with_metrics_store` + pub accessor; mount wiring.
- Catalogue registration for `SessionToolRole::ProjectHome` only; the three offered-tool lists; prompt lines; tool-table row (at wrap).

## Boundaries

- No new store behaviour (n8 owns queries and aggregates); no new series (n14).
- Not offered to ordinary or conversation-spawner sessions.

## Placement

**Streak:** `#bounds` — n13 of 14
**Unit:** stack `limits` — position 8 of 9 (n1 · n2 · n8 · n9 · n10 · n11 · n12 · **n13** · n14)
**Base:** `feature/bounds/room-outbox` (n12)
**Why stacked:** consumes n8's `MetricsStore`. Above n9–n12 for line order only.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n8` metrics-store | `MetricsStore::{list_series, query}`, `SeriesQuery`, `Aggregate`, `TimeRange`, `QueryAnswer`; `Runtime::metrics_store` | the port calls them; acceptance tests record samples into a temp store and query through the tool | add aggregates, change the schema, or sample anything |

## Draft PR contract

First push: the tool definitions with their JSON schemas, the port trait with refusing defaults, the
daemon impl with `// TODO(metrics-tools): implement` bodies, the wiring accessor, catalogue entries, and
the failing tests. Builds clean.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** after n8 is green — the acceptance tests query real recorded samples.
**Concurrent with:** n14
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] Definitions + parsing + refusals
- [ ] Daemon port + wiring
- [ ] Catalogue, lists, prompt

## Technical Changes

### State A

- Project-home tools: `tddy-tool-engine/src/project_home_catalogue.rs` (`is_project_home_tool` :61-105, defs :276-292, roles :139/:178), gate `read_only.rs:24`; MCP `tddy-tools/src/exec_tool_admission.rs:68-87`; daemon dispatch `tddy-daemon-rpc/src/exec_tool/project_home.rs` ~:178, `DaemonProjectHome` ~:396; wiring pattern `svc_automations_wiring.rs`, `mount.rs:111-119`.
- Three offered-tool lists: `read_only.rs` tests (~:133), `exec_tool_admission.rs` tests (~:191), `tddy-daemon-rpc/tests/project_home_session_tools_acceptance.rs` (~:537).

### State B

- An orchestrator's `tools/list` shows both tools; calls return JSON answers or refusals naming the bad argument.

### Delta

- Files listed under Affected Packages; new `tddy-tool-engine/tests/metrics_tools.rs`, `tddy-daemon-rpc/tests/project_home_metrics_tools_acceptance.rs`.

## Implementation Milestones

- [ ] Tool-engine definitions + parsing tests
- [ ] Daemon impl + acceptance tests
- [ ] Wiring + lists + prompt

## Testing Plan

Tool-engine: unit tests of parsing/refusals with a port double. Daemon-rpc: acceptance tests through
`ExecuteTool` as an orchestrator caller (the automations acceptance harness), over a temp `MetricsStore`
filled with explicit samples.

## Acceptance Tests

**tddy-tool-engine** — `packages/tddy-tool-engine/tests/metrics_tools.rs`
- `a_relative_from_is_resolved_against_now`
- `from_after_to_is_refused_naming_both`
- `an_unknown_aggregate_is_refused_naming_the_allowed_ones`

**tddy-daemon-rpc** — `packages/tddy-daemon-rpc/tests/project_home_metrics_tools_acceptance.rs`
- `an_orchestrator_lists_the_series_recorded_in_the_last_hour`
- `an_orchestrator_queries_resident_memory_over_an_hour_in_five_minute_steps`
- `rate_over_a_counter_series_returns_per_second_increases`
- `an_unknown_series_is_refused_naming_it`
- `an_answer_over_a_thousand_points_is_capped_and_says_so`
- `an_ordinary_session_is_not_offered_the_metrics_tools`

## Technical Debt & Production Readiness

_(populated during development)_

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

- **Orchestrators only** (operator, 2026-12-04).
- **1,000-point cap** keeps one answer within a tool result budget; the caller widens `step_secs` instead.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-metrics-tools-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-tool-engine`, `./test -p tddy-daemon-rpc`, `./test -p tddy-session-lifecycle`, `./test -p tddy-tools`, `./test -p tddy-daemon`) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p tddy-tool-engine -- -D warnings`, `cargo clippy -p tddy-daemon-rpc -- -D warnings`, `cargo clippy -p tddy-session-lifecycle -- -D warnings`, `cargo clippy -p tddy-tools -- -D warnings`, `cargo clippy -p tddy-daemon -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
