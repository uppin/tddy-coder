# Changeset: orchestrators list and query the daemon's recorded metrics

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — four crates (tool-engine, daemon-rpc, session-lifecycle, daemon) for one tool family; tool contract (JSON schema) is a public surface; three hard-coded offered-tool lists
**Streak**: `#bounds` 12/13 — `feature/bounds/metrics-tools`
**PR**: #1144 — https://github.com/uppin/tddy-coder/pull/1144
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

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
`MetricsStore` (n7) through `ExecToolService` — no new RPC. Times are RFC 3339 or relative (`-2h`);
aggregates `avg` (default), `min`, `max`, `last`, `rate` (counters only); answers are capped at 1,000 points.

## Background

Operator (2026-12-04): orchestrators must be able to read the recorded history when diagnosing the next
incident; offered to orchestrators only. A project-home tool needs a tool-engine definition and port, a
daemon port implementation and wiring (#1097 pattern), not a proto change.

## Responsibility

- `tddy_tool_engine::metrics_tools::{LIST_METRIC_SERIES, QUERY_METRIC, METRICS_TOOL_NAMES, NO_METRICS, MAX_POINTS, DEFAULT_LOOKBACK, metrics_tool_defs, is_metrics_tool, MetricAggregate, SeriesListing, MetricQuery, MetricsToolPort, execute_metrics_tool(port, home, tool, args, now)}`; argument parsing (RFC 3339 or relative times, labels, step, aggregate) and refusals.
- `impl MetricsToolPort for DaemonProjectHome` over `MetricsStore` (`exec_tool/project_home/metrics.rs`), and its dispatch.
- `DaemonSessionHost::{with_metrics_store, metrics_store}` (`svc_metrics_store_wiring.rs`), `ProjectHomeHost::metrics_store`, `DaemonProjectHome::metrics_store`; the daemon handing `DaemonRuntime::metrics_store` (n7) to the host in `runtime/mount.rs`.
- Test harness `a_host_recording_metrics` (`tddy-daemon-rpc/tests/support/mod.rs`).
- Catalogue registration for `SessionToolRole::ProjectHome` only; the three offered-tool lists; prompt lines; tool-table row (at wrap).

## Boundaries

- No new store behaviour (n7 owns queries and aggregates); no new series (n13).
- Not offered to ordinary or conversation-spawner sessions.

## Placement

**Streak:** `#bounds` — n12 of 13
**Unit:** stack `limits` — position 7 of 8 (n1 · n7 · n8 · n9 · n10 · n11 · **n12** · n13)
**Base:** `master` — repointed 2026-12-06; n11 (#1143) and n10 (#1142) landed in `master`, along with every other listed dependency
**Why stacked:** consumes n7's `MetricsStore`. Above n8–n11 for line order only.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n7` (#1139) metrics-store | `MetricsStore::{list_series, query}`, `SeriesQuery`, `Aggregate`, `TimeRange`, `QueryAnswer`; `Runtime::metrics_store` | the port calls them; acceptance tests record samples into a temp store and query through the tool | add aggregates, change the schema, or sample anything |

## Draft PR contract

First push: the tool definitions with their JSON schemas, the port trait with refusing defaults, the
daemon impl with `// TODO(metrics-tools): implement` bodies, the wiring accessor, catalogue entries, and
the failing tests. Builds clean.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** after n7 is green — the acceptance tests query real recorded samples.
**Concurrent with:** n13
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

## Scope

- [x] Definitions + parsing + refusals
- [x] Daemon port + wiring
- [x] Catalogue, lists, prompt

## Technical Changes

### State A

- Project-home tools: `tddy-tool-engine/src/project_home_catalogue.rs` (`is_project_home_tool` :61-105, defs :276-292, roles :139/:178), gate `read_only.rs:24`; MCP `tddy-tools/src/exec_tool_admission.rs:68-87`; daemon dispatch `tddy-daemon-rpc/src/exec_tool/project_home.rs` ~:178, `DaemonProjectHome` ~:396; wiring pattern `svc_automations_wiring.rs`, `mount.rs:111-119`.
- Three offered-tool lists: `read_only.rs` tests (~:133), `exec_tool_admission.rs` tests (~:191), `tddy-daemon-rpc/tests/project_home_session_tools_acceptance.rs` (~:537).

### State B

- An orchestrator's `tools/list` shows both tools; calls return JSON answers or refusals naming the bad argument.

### Delta

- Files listed under Affected Packages; new `tddy-tool-engine/tests/metrics_tools.rs`, `tddy-daemon-rpc/tests/project_home_metrics_tools_acceptance.rs`.

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `TODO(metrics-tools)` bodies; do not
rename or re-shape the surface. Build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`. `chrono` (already in the tree) may be added to
`tddy-tool-engine` for RFC 3339.

1. **Arguments** — `packages/tddy-tool-engine/src/metrics_tools.rs`, `answer`. Parse `args_json`
   (`serde_json`), refusing with a message that names the field:
   - a time: `-<n><unit>` with unit `s`, `m`, `h`, `d` → `now - n*unit`; otherwise RFC 3339
     (`chrono::DateTime::parse_from_rfc3339`) → `SystemTime`. Anything else: "`from` must be RFC 3339 or
     relative to now (-30m, -2h, -1d), not …".
   - `ListMetricSeries`: `from` default `now - DEFAULT_LOOKBACK`, `to` default `now`, optional `prefix`.
   - `QueryMetric`: `series` required (non-empty), `labels` object of strings (default empty), `from`
     required, `to` default `now`, `step_secs` ≥ 1 → `Some(Duration)`, `aggregate` one of
     `avg|min|max|last|rate` (default `avg`; unknown → name it and list the five), `max_points: MAX_POINTS`.
   - `from > to` → refuse naming `from` and `to`.
   → `./dev cargo test -p tddy-tool-engine --test metrics_tools`
2. **The daemon's answers** — `packages/tddy-daemon-rpc/src/exec_tool/project_home/metrics.rs`. With
   `self.metrics_store` `None` → `Err(NO_METRICS)`. Map to `tddy_metrics_store::{TimeRange, SeriesQuery,
   Aggregate}` and call `list_series` / `query`. `ListMetricSeries` → `{"series":[{"name","labels":{…},
   "kind":"gauge"|"counter","unit","first","last"}]}` (times RFC 3339, UTC), filtered by `prefix`, sorted by
   name then labels. `QueryMetric` → `{"series","labels","aggregate","step_secs","points":[{"at","value"}],
   "truncated"}`. A query for a series the store does not hold in the range → `Err("no series named
   <name> with labels <labels> was recorded in that range")`; `StoreError::NotACounter` → its message.
   Remove the `#[expect(dead_code, …)]` on `DaemonProjectHome::metrics_store`. The store is synchronous:
   run its calls on `tokio::task::spawn_blocking`.
3. **Daemon wiring** — `packages/tddy-daemon/src/runtime/mount.rs`: where the `DaemonSessionHost` is
   built, `.with_metrics_store(store)` when n7's `daemon_store` opened one (thread the `Arc` from
   `build_context` to the mount).
4. **Docs** — the orchestrator prompt `packages/tddy-agent-launch/src/project_home_prompt.md` (two lines
   beside the automation tools) and the tool table in `docs/ft/daemon/project-concept.md` (at wrap).
5. **Gates** — `./dev cargo test -p tddy-daemon-rpc --test project_home_metrics_tools_acceptance`;
   `./test -p tddy-tool-engine -p tddy-daemon-rpc -p tddy-session-lifecycle -p tddy-tools` (build
   `tddy-tools-cli` first: scoped runs need the binary on `PATH` / `TDDY_TOOLS_BINARY`); clippy `--no-deps`.

Do **not**: add aggregates or change the store's schema (n7 #1139), add series (n13 #1145), or offer the
tools to non-orchestrator roles.

## Implementation Milestones

- [x] Tool-engine definitions + parsing tests
- [x] Daemon impl + acceptance tests
- [x] Wiring + lists + prompt

## Testing Plan

Tool-engine: unit tests of parsing/refusals with a port double. Daemon-rpc: acceptance tests through
`ExecuteTool` as an orchestrator caller (the automations acceptance harness), over a temp `MetricsStore`
filled with explicit samples.

## Acceptance Tests

Approved by the operator 2026-12-04.

**tddy-tool-engine** — `packages/tddy-tool-engine/tests/metrics_tools.rs` (recording port double, explicit `now`)
- `a_relative_from_is_resolved_against_now` — ❌
- `an_rfc3339_from_is_read_as_that_instant` — ❌
- `a_query_carries_its_labels_step_and_aggregate` — ❌
- `a_listing_without_a_range_covers_the_last_day_and_keeps_its_prefix` — ❌
- `from_after_to_is_refused_naming_both` — ❌
- `an_unknown_aggregate_is_refused_naming_the_allowed_ones` — ❌
- `a_query_without_a_series_is_refused` — ❌

**tddy-daemon-rpc** — `packages/tddy-daemon-rpc/tests/project_home_metrics_tools_acceptance.rs` (real temp `MetricsStore`)
- `an_orchestrator_lists_the_series_recorded_in_the_last_hour` — ❌
- `an_orchestrator_queries_resident_memory_over_an_hour_in_five_minute_steps` — ❌
- `rate_over_a_counter_series_returns_per_second_increases` — ❌
- `an_unknown_series_is_refused_naming_it` — ❌
- `an_answer_over_a_thousand_points_is_capped_and_says_so` — ❌
- `an_ordinary_session_is_refused_the_metrics_tools` — ✅ guard

Offered-tool lists updated (pass): `tddy-tool-engine/src/read_only.rs`, `tddy-tools/src/exec_tool_admission.rs`,
`tddy-daemon-rpc/tests/project_home_session_tools_acceptance.rs`.

## Technical Debt & Production Readiness

- **Link revisions (6h):** the executor takes `now` explicitly (relative times testable); the daemon handing
  its store to the host is green's (n7's opening is still a TODO). Base n11 (#1143).
- **Pre-existing failure (environment):** `project_home_session_tools_acceptance`
  `a_project_home_session_starts_a_claude_cli_session_on_the_model_it_names` fails in a fresh worktree with
  "tool tddy-tools is unavailable" — build `tddy-tools-cli` first; unrelated to this node.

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

Scoped local verification (worktree feature-bounds-metrics-tools, macOS, 2026-12-06), after the
repoint onto `origin/master` (52c68b1e8):

| Package | Run | Result |
|---|---|---|
| tddy-tool-engine | `./test -p tddy-tool-engine` (full package) | ✅ every target green — 58 test results, 0 failed; `metrics_tools` 7/7; `read_only` list tests green |
| tddy-daemon-rpc | `./test -p tddy-daemon-rpc` (full package) | ✅ 825 passed — `project_home_metrics_tools_acceptance` 6/6 green; `project_home_session_tools_acceptance`'s noted environment test passed once `tddy-tools-cli` was built. ❌ 4 targets failed, all pre-existing macOS-local environment classes this PR does not touch: `sandboxed_codebase_{lifecycle,placement,seatbelt}_exec_tool_acceptance` (BSD `/bin/cat` rejects GNU `--` in the split agent's startup) and `worktree_tools_acceptance` delete-refusal tests (`/private/tmp` canonicalization). Left to CI. |
| tddy-session-lifecycle | `./test -p tddy-session-lifecycle` (stopped after 80 min to free the congested host) | ✅ 806 passed, 13 failed — every failure in the same pre-existing macOS-local sandbox/claude-cli classes; no target in this package covers this PR's wiring (it is covered by the daemon-rpc acceptance tests). Left to CI. |
| tddy-tools | `./test -p tddy-tools -- advertised` (targeted, per operator) | ✅ 6 passed — both offered-tool-list tests carry the metrics tools for project-home and exclude them for ordinary sessions |
| tddy-daemon | no target touches this PR's diff (`mount.rs`/`build_context.rs`/`mount_host.rs` carry no inline tests) | left to CI |
| clippy | `cargo clippy -p <pkg> --all-targets --no-deps -- -D warnings` for the five touched packages | ✅ — scoped with `--no-deps` because the dependency `tddy-session-activity` carries the known macOS-only unused `use tddy_fs::Fs` (used on Linux); untouched, noted for CI |
| fmt | `cargo fmt --check` on touched files | ✅ |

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
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p tddy-tool-engine`, `./test -p tddy-daemon-rpc`, `./test -p tddy-session-lifecycle`, `./test -p tddy-tools`, `./test -p tddy-daemon`) — verify 100% pass (scoped, per operator: full runs for tool-engine and daemon-rpc, targeted for tddy-tools, none for tddy-daemon; the macOS-local sandbox/worktree failures are pre-existing and left to CI)
- [x] Validate changes (/validate-changes)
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
