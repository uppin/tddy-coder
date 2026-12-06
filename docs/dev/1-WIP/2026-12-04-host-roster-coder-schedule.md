# Changeset: a Coder host's scheduled shutdown can be set, extended and cancelled

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — a proto contract change (three RPCs) plus a REST adapter seam (two Coder endpoints), one crate otherwise
**Streak**: `#host-roster` 7/10 — `feature/host-roster/coder-schedule`
**PR**: [#1126](https://github.com/uppin/tddy-coder/pull/1126) (draft)

## Initial Discovery

[2026-12-04-host-roster-coder-schedule-initial-discovery.md](./2026-12-04-host-roster-coder-schedule-initial-discovery.md)
— Exploration 2 § Q2 (Coder) is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-11-16-coder-hosts-never-run-against-a-real-deployment.md](../todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md) | **During.** Whether `PUT /ttl` also moves the running build's deadline differs between Coder versions; this node re-reads the state after every operation, so the answer is what Coder reports either way. The live run stays the entry's. |

## Affected Packages

- **tddy-host-service**: `coder_rest.rs` (two endpoints), `coder_lifecycle.rs` (three operations + capabilities), `service/host_lifecycle.rs` (three handlers)
- **tddy-service**: `proto/host.proto` — three RPCs

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-schedule.md](../../ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-schedule.md)

## Summary

Implements `set_shutdown` / `extend_shutdown` / `cancel_shutdown` for the Coder provider over
`PUT /api/v2/workspaces/{id}/ttl` and `PUT /api/v2/workspaces/{id}/extend`, advertises them, and
serves them as `SetHostShutdown` / `ExtendHostShutdown` / `CancelHostShutdown`.

## Responsibility

- `CoderWorkspaceApi::{put_ttl, put_extend}` — two methods **added to n3's trait with default bodies
  that refuse** (`CoderRestError::Unusable("this client cannot change a workspace schedule")`), so n3's
  test fakes keep compiling — and their `CoderRestClient` overrides.
- `CoderHostLifecycle::{set_shutdown, extend_shutdown, cancel_shutdown}`; its capabilities with the
  three schedule flags on.
- `host.proto` `SetHostShutdown`, `ExtendHostShutdown`, `CancelHostShutdown` + messages; handlers.
- `MAX_EXTEND_BY_MS` (24 h); `NO_SCHEDULE_CLIENT` (the defaults' refusal). A set that finds auto-stop off
  turns it on with the distance to `at` as the TTL.
- Handlers in a new `service/host_shutdown.rs` (n3's `service/host_lifecycle.rs` is not edited).
- **Edits to n3's tests (6h, approved 2026-12-04):** a Coder host now advertises the schedule operations, so
  the capability assertions in `coder_lifecycle_acceptance.rs` and `host_lifecycle_rpc_acceptance.rs` say so,
  and `…_start_stop_only` is renamed `…_its_operations`.

## Boundaries

- No change to the port trait (n3 owns it, incl. the `Unsupported` defaults that other providers keep).
- No start/stop change. No roster, tools, activities or UI.

## Placement

**Streak:** `#host-roster` — n7 of 10
**Unit:** stack `task-log` — position 7 of 10 (n1 · … · n6 · **n7** · n8 · n9 · n10)
**Base:** `feature/host-roster/vm-lifecycle` (n6)
**Why stacked:** implements the schedule half of n3's Coder provider and re-reads n3's `state()`.
Above n6 only because the stack is a line.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n3` coder-lifecycle (#1122) | `HostLifecycle` trait with schedule methods, `CoderHostLifecycle`, `CoderWorkspaceApi`, `CoderWorkspaceDetail` (incl. `id`, `deadline_unix_ms`, `max_deadline_unix_ms`, `ttl_ms`), `state()`, the handler module and routing | implements the three methods on the provider, extends the API trait, answers `state()` after each op | change the trait, the state mapping or start/stop |

## Draft PR contract

First push: the two `CoderWorkspaceApi` methods, the three provider methods and handlers (bodies
`// TODO(coder-schedule): implement`), the proto RPCs, and the failing tests below.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** after n3 is green — every test asserts the state re-read through n3's
`state()` (behaviour need).
**Concurrent with:** n8, n9, n10
**Blocks:** n9, n10 (surface: the RPCs)

    n1 ⇒ n3, n4, n5, n6, n8, n9      n1 → n2
    n3 ⇒ n7                          n3 → n4, n6, n8, n9, n10
    n4 ⇒ n8, n9                      n4 → n5, n10
    n5 ⇒ n9      n7 → n9, n10      n2 → n10

## Scope

- [x] REST: `PUT /ttl {ttl_ms|null}`, `PUT /extend {deadline}`
- [x] Provider: set / extend / cancel with refusals; re-read after each
- [x] Capabilities advertise the three
- [x] Proto + handlers + routing

## Technical Changes

### State A

n3: `CoderHostLifecycle` with schedule methods defaulting to `Unsupported`; `CoderWorkspaceApi::workspace`
reads `id`, build status/transition, `deadline`, `max_deadline`, `ttl_ms`.

### State B

| Operation | Preconditions | Calls | Refusal |
|---|---|---|---|
| set `at` | running; `at` in the future | `PUT /ttl {ttl_ms: at − now}` when `ttl_ms` is null, then `PUT /extend {deadline: at}` | `NotApplicable("the workspace is not running")`, `NotApplicable("the time is in the past")` |
| extend `by` | running; a deadline exists; `by ≤ 24 h` | `PUT /extend {deadline: deadline + by}` | `NotApplicable("the workspace has no scheduled shutdown to extend")` |
| cancel | running | `PUT /ttl {ttl_ms: null}` | `NotApplicable("the workspace is not running")` |

A Coder 400/403 → `Rejected(<Coder's message>)` (e.g. beyond `max_deadline`). After each call the
provider answers `self.state()`.

```rust
#[async_trait] pub trait CoderWorkspaceApi {   // + two defaulted methods (n3 owns the trait and `workspace`)
    async fn put_ttl(&self, creds: &CoderCredentials, workspace_id: &str, ttl_ms: Option<u64>) -> Result<(), CoderRestError>;
    async fn put_extend(&self, creds: &CoderCredentials, workspace_id: &str, deadline_unix_ms: u64) -> Result<(), CoderRestError>;
}
```

```proto
rpc SetHostShutdown (SetHostShutdownRequest) returns (HostShutdownResponse);
rpc ExtendHostShutdown (ExtendHostShutdownRequest) returns (HostShutdownResponse);
rpc CancelHostShutdown (CancelHostShutdownRequest) returns (HostShutdownResponse);
message SetHostShutdownRequest { string session_token = 1; string host_id = 2; uint64 at_unix_ms = 3; }
message ExtendHostShutdownRequest { string session_token = 1; string host_id = 2; uint64 by_ms = 3; }
message CancelHostShutdownRequest { string session_token = 1; string host_id = 2; }
message HostShutdownResponse { HostLifecycleState state = 1; }
```

### Delta

- **tddy-host-service**: `coder_rest.rs`, `coder_lifecycle.rs`, `service/host_lifecycle.rs`.
- **tddy-service**: `host.proto`.
- **tddy-client-web** / **tddy-rust-typescript-tests**: regenerated `host_pb.ts`.

## Implementation Milestones

- [x] REST endpoints
- [x] Provider operations + refusals
- [x] RPCs

## Testing Plan

Provider tests over a fake `CoderWorkspaceApi` that records calls and mutates its workspace detail
the way Coder does; handler tests in-process; the two REST calls against the local HTTP stub n3
introduced.

## Acceptance Tests

**tddy-host-service** — `packages/tddy-host-service/tests/coder_schedule_acceptance.rs`
- `extending_a_running_workspace_moves_its_deadline_by_the_given_time_and_answers_the_new_one`
- `setting_a_shutdown_on_a_manual_shutdown_workspace_turns_auto_stop_on_and_answers_the_time`
- `cancelling_turns_auto_stop_off_and_answers_what_coder_now_reports`
- `each_schedule_operation_on_a_stopped_workspace_is_refused_as_not_running`
- `extending_a_workspace_with_no_deadline_is_refused`
- `a_coder_refusal_is_returned_with_coders_message`
- `a_coder_host_advertises_set_extend_and_cancel`

**tddy-host-service** — `packages/tddy-host-service/tests/host_shutdown_rpc_acceptance.rs`
- `extend_host_shutdown_answers_the_state_after_the_change`
- `set_host_shutdown_on_an_ssh_host_is_refused_naming_the_host_kind`

## Technical Debt & Production Readiness

_(populated during development)_

**Red-step baseline (2026-12-04):** `./dev cargo clippy -p tddy-host-service -p tddy-service --all-targets --no-deps -- -D warnings`
clean. Red: 7 provider tests at `TODO(coder-schedule)` (one reaches n3's `capabilities` TODO — the planned behaviour
need on n3), 2 RPC tests (handlers `unimplemented`).

**Green-step result (2026-12-06):** all red tests green. `./test -p tddy-host-service`: 21/21 targets ok, 0 failed
(217 lib tests + 13 acceptance targets incl. the 9 schedule, 8 REST and 4 RPC tests — the REST and RPC suites grew
during validation: two more REST status cases, two RPC happy paths for `set`/`cancel`, and the 24 h extend-cap
provider test). Clippy (`-p tddy-host-service -p tddy-service --all-targets --no-deps -D warnings`) clean;
`cargo fmt` clean. Added beyond the red set: the REST suite (`tests/coder_schedule_rest_acceptance.rs`, per the
Testing Plan — red first at the `todo!`s) and the planned-behaviour tests the red set could not carry
(`setting_a_shutdown_in_the_past_is_refused_and_nothing_is_sent_to_coder` once the fixtures went clock-relative;
the 24 h cap from validation).

## Decisions & Trade-offs

- **Re-read after every operation**: Coder versions differ in what `/ttl` does to the running build;
  the answer is what Coder reports, not what was asked.
- **Set turns auto-stop on first**: an `/extend` on a manual-shutdown workspace is refused by Coder.
- **The provider polices the past; Coder judges the future** (green, 2026-12-06): `set_shutdown` refuses
  `at` in the past itself ("the time is in the past") before any call; whether a *future* time is
  acceptable (e.g. beyond the template's max deadline) is Coder's judgement, arriving as `Rejected` in
  its own words. This is the same split the re-read decision already draws.
- **Schedule fixtures are clock-relative** (green, 2026-12-06): the red fixtures pinned absolute
  timestamps authored 2026-12-04, which the calendar overtook and which the past-time refusal would
  refuse. `coder_schedule_acceptance.rs` / `host_shutdown_rpc_acceptance.rs` now derive their deadline
  from a shared `a_deadline()` helper (now + 24 h) — same assertions, same semantics; the REST wire
  tests keep an absolute value because they pin the exact RFC3339 string.
- **`NoLifecycle` refuses the schedule ops naming its kind** (green, 2026-12-06): start/stop already
  refused with the kind's reason; the schedule ops fell through to the port trait's generic default,
  which the reviewed SSH refusal test rejects. The trait and its defaults are untouched; no test pins
  the generic wording, and `tddy-vm`'s provider keeps its own kind-naming override.
- **A 400/403 on a change endpoint is `Rejected`, not `Unusable`**: a change refusal is the deployment
  saying no, not an answer the client cannot read; `workspace()`'s generic mapping stays for reads.

## Refactoring Needed

### From /validate-changes

None — no critical, no warning (2026-12-06 run).

### From /validate-tests

Run 2026-12-06 over the 18 new/changed tests (read against `fluent-tests` generic + rust/std-test references). 0 critical, 2 warnings, 5 minor:

- ⚠️ `tests/coder_schedule_acceptance.rs` `each_schedule_operation_on_a_stopped_workspace_is_refused_as_not_running` drives three operations through one loop — one behaviour per test would want `#[rstest]` cases or three tests. **Left as reviewed**: the test is user-reviewed, its single assertion is exact per op via the `op` field, and restructuring it is a style change, not a fix. Recorded here and in the PR body.
- ⚠️ the 24 h extend cap had no test → closed in this PR: `extending_by_more_than_24_hours_is_refused_and_nothing_is_sent_to_coder` (below).
- Minor, applied: justification comment on the deliberately loose `starts_with` ttl assertion; `a_coder_host_advertises_set_extend_and_cancel` now `#[test]` with three attributed asserts; +2 REST cases (403 → `Rejected`, server failure → `Unusable`); +2 RPC happy paths (`set`/`cancel`) with the `ARunningDevbox` fake extended Coder-like; `HOUR` stays per-file (two files, one constant each — no drift risk while both mirror the production `HOUR_MS`).
- Minor, recorded not applied: `*_acceptance.rs` file naming follows n3's local convention in this directory; a repo-wide rename is not this PR's.

### From /validate-prod-ready

Run 2026-12-06 over the seven production files (+ proto). 0 blockers. The one warning (the untested 24 h cap) is closed by the new provider test. Everything else verified deliberate and documented: the defaulted `put_ttl`/`put_extend` refusals (designed seam, not a fallback), `saturating_sub` + double clock read (guarded by the past refusal), the `>0` deadline re-guard, 400/401/403 → `Rejected` on change endpoints. No mock code in production paths, no debug output, no TODO/FIXME added.

### From /analyze-clean-code

Run 2026-12-06. **Score B** — no must-refactor items.

- File length: `coder_rest.rs` 597 whole-file lines (+169 this PR) — **under the 500 production-line budget** (≈404 before `#[cfg(test)]`; the step 3.5 gate did not flag it). Needs-attention proposal on record: split `coder_schedule_rest.rs` (the two `put_*` + `change_outcome`) and `coder_timestamp.rs` (the RFC3339 codec) when the file warrants its own PR; nothing entangled. Not split mid-PR.
- Duplication: the three RPC handlers mirror `service/host_lifecycle.rs`'s idiom (one explicit handler per RPC, each differing in its one distinctive line) — acceptable at three instances; factor if a fourth lifecycle RPC lands (n9/n10 surface). `put_ttl`/`put_extend` client twins — acceptable at two. The truncated-body `Unusable` construction was hoisted into `unusable_response()` beside `rejection_message()` in this PR.
- Magic value fixed: `MAX_EXTEND_BY_MS` now derives from a named `HOUR_MS`.

## Validation Results

### /validate-changes

Run 2026-12-06 against `origin/master` (base repointed after #1125 squash-merged; leak check clean —
3 commits, all this PR's own):

| Package | Build | Notes |
|---|---|---|
| tddy-host-service | ✅ Pass | also `./test -p tddy-host-service` 21/21 targets ok |
| tddy-service | ✅ Pass | proto unchanged in green; consumers compile |

- Stack boundary: ✅ clean — only this PR's files; port trait untouched (additive `ALL_OPS` const +
  `NoLifecycle` overrides required by the reviewed SSH refusal test); no `## Dependencies` symbol
  implemented here; no unplanned deletions.
- Stubs: no `TODO(coder-schedule)` / `todo!` / `unimplemented!` left in `tddy-host-service/src`
  (the three remaining `TODO` hits are pre-existing `host-stats-footer` / `host-desktops` markers).
- Changeset sync: Scope and Milestones marked complete; 🆕 items recorded (REST suite, past-time
  refusal + clock-relative fixtures, `NoLifecycle` overrides) — all claimed by this document's
  Testing Plan / reviewed red tests, none deferred.
- Risks: no Critical, no Warning. Info: the live-deployment question (`PUT /ttl` vs the running
  build's deadline) stays with `docs/dev/todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md`,
  as its Prerequisites verdict already records.
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-04-host-roster-coder-schedule-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
