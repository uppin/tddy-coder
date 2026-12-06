# Changeset: App debug tools — n4 `inspect`: registered app state and CSS/DOM queries (#app-debug 4/5)

**Date**: 2026-12-06
**Status**: 🚧 In Progress (pass 2 — planning docs committed; surface + failing tests pending a build slot)
**Type**: Feature
**Complexity**: 3 — mostly page-side logic in two web packages, plus two tool definitions on n2's path.

## Initial Discovery

The full codebase exploration behind this plan is in
[initial-discovery.md](./2026-12-06-app-debug-inspect-initial-discovery.md): the streak's whole-work
dump, copied. State A below is distilled from it.

## Affected Packages

| Package | Change |
|---|---|
| [`tddy-react-commons`](../../../packages/tddy-react-commons/) | `src/debug/stateReaders.ts`: `registerDebugStateReader(name, read)`, list, read (JSON, size cap with a truncation marker) |
| [`tddy-client-web`](../../../packages/tddy-client-web/) | `src/appDebug/domQuery.ts`: read-only selector query; answers `ReadState` and `QueryDom` requests |
| [`tddy-web`](../../../packages/tddy-web/), [`tddy-session-web`](../../../packages/tddy-session-web/) | stores opt in with non-secret slices: session runtime registry, connection providers, notification registry, agent activity |
| [`tddy-service`](../../../packages/tddy-service/) | `app_debug.proto`: `ReadState` and `QueryDom` request/answer bodies |
| [`tddy-tool-engine`](../../../packages/tddy-tool-engine/) | `AppDebugReadState`, `AppDebugQueryDom` |

## Related Feature Documentation

- This node's PRD: [PRD-2026-12-06-app-debug-inspect.md](../../ft/coder/1-WIP/PRD-2026-12-06-app-debug-inspect.md)
- The feature design of record: n1's PRD on `plan/app-debug-tools` (#1160), § The tools, threat T9

## Summary

A granted session reads the app state that stores explicitly register, and runs read-only CSS/DOM
queries in an attached window. This works the same in a browser tab and in the desktop webview,
because neither capability evaluates code.

## Responsibility

n4 owns:
- `registerDebugStateReader` and the reader allow-list;
- the DOM query runner and its redaction;
- the two tools;
- the store opt-ins.

## Boundaries

n4 does **not**:
- evaluate scripts;
- register a reader for token, vault or credential stores;
- mutate the DOM;
- add a request path (it uses n2's);
- re-check the gate (it calls n1's).

## Placement

**Streak:** `#app-debug` — n4 of 5
**Unit:** stack `windows` — position 4 of 5 (n1 · n2 · n3 · **n4** · n5)
**Base:** `feature/app-debug/eval-browser` (n3)
**Why stacked:** it needs n2's request path. It sits above n3 only because a registered stack is
linear: it neither consumes nor is consumed by n3.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `windows` (#1160) | gate, registry, audit | `decide` before each call | change the gate |
| n2 `logs` | `Request` / `AnswerRequest`, `RequestPump` | `ReadState` and `QueryDom` are ordinary requests | add a stream or RPC |
| n3 `eval-browser` | (nothing consumed; ancestor only by linearisation) | — | depend on eval in any way |

## Draft PR contract

Commit 2 (pending the build slot) publishes:
- `registerDebugStateReader`;
- the `AppDebugReadState` and `AppDebugQueryDom` schemas;
- the `domQuery` signature;
- the failing tests below.

## Green wave

**Wave:** 3 of 4
**Greenable independently:** no. It needs n2's request path (⇒ n2).
**Concurrent with:** n3 (`feature/app-debug/eval-browser`). It does not need n3, so it can be greened
alongside it.
**Blocks:** none. n5 sits above it only by linearisation.

    n1 ⇒ n2      n2 ⇒ n3      n2 ⇒ n4      n3 ⇒ n5

## Scope

- [ ] State reader registry: allow-list, JSON, size cap with a truncation marker; list and read
- [ ] Opt-ins: non-secret slices of the session runtime registry, connection providers, notification registry, agent activity
- [ ] `AppDebugQueryDom`:
  - selector plus an optional root;
  - match count, then up to the limit (≤ 50) per element: tag, id, classes, attributes (values
    truncated), text excerpt (≤ 200 chars), bounding box, visibility, and ≤ 20 named computed-style
    properties;
  - redacts password values and `data-debug-redact` subtrees.
- [ ] Threat-model mitigation T9 (state and DOM part)

## Technical Changes

### State A (after n2)

- Requests reach windows.
- App state lives in rxjs stores, module singletons, class registries and React contexts, none
  readable from outside.
- Nothing answers DOM queries.

### State B

- Stores call `registerDebugStateReader("sessions.runtime", () => slice)`.
- The page answers `ReadState { name? }` (a list when `name` is absent) and `QueryDom { selector,
  root?, limit, styles[] }`, both read-only.

### Delta

- **tddy-react-commons**: `debug/stateReaders.ts`.
- **tddy-client-web**: `appDebug/domQuery.ts` + answering.
- **tddy-web / tddy-session-web**: opt-ins.
- **tddy-service / tddy-tool-engine**: bodies + two tools.

## Implementation Milestones

- [ ] Reader registry + opt-ins + `AppDebugReadState`
- [ ] DOM query + redaction + `AppDebugQueryDom`

## Testing Plan

### Acceptance tests

- [ ] **Unit** `packages/tddy-client-web/src/appDebug/domQuery.test.ts`:
  - `a_selector_query_returns_tag_classes_box_and_the_requested_computed_styles`
  - `a_password_inputs_value_and_a_data_debug_redact_subtree_are_redacted`
  - `results_are_capped_at_the_requested_limit_with_the_total_match_count`
- [ ] **Unit** `packages/tddy-react-commons/src/debug/stateReaders.test.ts`:
  - `only_registered_readers_are_listed_and_readable`
  - `a_reader_result_over_the_cap_is_truncated_with_a_marker`
- [ ] **Integration** `packages/tddy-daemon-rpc/tests/app_debug_inspect_acceptance.rs`:
  - `query_dom_and_read_state_round_trip_through_an_attached_window`

## Decisions & Trade-offs

Inherits D1–D10 from n1's PRD (#1160): D7 (CSS/DOM queries) in particular.
- **State is an explicit allow-list, not object walking.** A store has to choose what it exposes, so
  secrets never leak by reachability.

## Technical Debt & Production Readiness

## Refactoring Needed

### From /ft-dev (acceptance test creation)
### From /red (TDD red phase)
### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

| Validation | Last Run | Status |
|---|---|---|
| /validate-changes | Not yet run | Pending |
| /validate-tests | Not yet run | Pending |
| /validate-prod-ready | Not yet run | Pending |
| /analyze-clean-code | Not yet run | Pending |

## TODO

- [x] Record initial discovery (`2026-12-06-app-debug-inspect-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Pass 2 commit 2 — API surface + failing tests (waits for the build slot)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
