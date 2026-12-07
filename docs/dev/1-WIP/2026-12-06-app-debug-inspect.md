# Changeset: App debug tools — n4 `inspect`: registered app state and CSS/DOM queries (#app-debug 4/5)

**Date**: 2026-12-06
**Status**: 🚧 In Progress (green implemented — scoped gates green locally; validating)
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

Published (commit 2, pass 2):
- `app_debug.proto`: `WindowRequest.read_state = 7` (`ReadState { name }`, empty lists the readers),
  `WindowRequest.query_dom = 8` (`QueryDom { selector, root, limit, styles }`); answers
  `StateReaders`, `StateValue { name, json, truncated }`, `DomMatches { total, elements }` with
  `DomElement { tag, id, classes, attributes, text, box, visible, styles }`; regenerated `*_pb.ts`.
- `app_debug_tools`: `AppDebugReadState`, `AppDebugQueryDom`.
- `tddy-react-commons/debug` (new export): `registerDebugStateReader`, `listDebugStateReaders`,
  `readDebugState`, `DEBUG_STATE_CAP`, `DEBUG_STATE_TRUNCATION_MARKER`.
- `tddy-client-web` `appDebug/domQuery.ts`: `queryDom(document, query)`, the limit/style/excerpt
  constants and `REDACTED`.
- The store opt-ins and the page's answering of `ReadState`/`QueryDom` are implementation (green).
- 6 acceptance and 5 unit tests, listed below.

## Green wave

**Wave:** 3 of 4
**Greenable independently:** partly. The DOM query and the reader registry exercise only n4's own
code and can go green alone. `app_debug_inspect_acceptance.rs` runs end to end, so it fails in n1's
`TODO(windows)` setup until n1 and n2 are green (behaviour need ⇒ n2 ⇒ n1).
**Concurrent with:** n3 (`feature/app-debug/eval-browser`). It does not need n3, so it can be greened
alongside it.
**Blocks:** none. n5 sits above it only by linearisation.

    n1 ⇒ n2      n2 ⇒ n3      n2 ⇒ n4      n3 ⇒ n5

## Scope

- [x] State reader registry: allow-list, JSON, size cap with a truncation marker; list and read
- [x] Opt-ins: non-secret slices of the session runtime registry, connection providers, notification registry, agent activity
- [x] `AppDebugQueryDom`:
  - selector plus an optional root;
  - match count, then up to the limit (≤ 50) per element: tag, id, classes, attributes (values
    truncated), text excerpt (≤ 200 chars), bounding box, visibility, and ≤ 20 named computed-style
    properties;
  - redacts password values and `data-debug-redact` subtrees.
- [x] Threat-model mitigation T9 (state and DOM part)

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

- [x] Reader registry + opt-ins + `AppDebugReadState`
- [x] DOM query + redaction + `AppDebugQueryDom`

## Testing Plan

### Acceptance tests

- [x] **Unit** `packages/tddy-client-web/src/appDebug/domQuery.test.ts`:
  - `a_selector_query_returns_tag_classes_box_and_the_requested_computed_styles`
  - `a_password_inputs_value_and_a_data_debug_redact_subtree_are_redacted`
  - `results_are_capped_at_the_requested_limit_with_the_total_match_count`
- [x] **Unit** `packages/tddy-react-commons/src/debug/stateReaders.test.ts`:
  - `only_registered_readers_are_listed_and_readable`
  - `a_reader_result_over_the_cap_is_truncated_with_a_marker`
- [x] **Integration** `packages/tddy-daemon-rpc/tests/app_debug_inspect_acceptance.rs`:
  - `query_dom_and_read_state_round_trip_through_an_attached_window`

### Unit tests (6f)

- `packages/tddy-client-web/src/appDebug/domQuery.test.ts`: a query inside the root selector only;
  a long text is cut to the excerpt; an invalid selector throws `SyntaxError` and changes nothing.
- `packages/tddy-react-commons/src/debug/stateReaders.test.ts`: unregistering removes a reader and a
  second registration replaces the first; a throwing reader answers an error value.

### Added in green (beyond the published contract)

- `packages/tddy-client-web/src/appDebug/answerInspectRequests.test.ts` (5 tests) — the page's
  answering glue is production code, so it is pinned too: the sorted reader list, the capped named
  read, the unregistered-name error, the `QueryDom` wire shape and a foreign request declined.
- The store opt-ins reach `tddy-chat-web` (the agent activity registry lives there), and the proto's
  three new answer variants required three classifier arms in `tddy-app-debug/src/eval.rs`'s
  answer-kind match — both beyond the Affected Packages table above; recorded here at green.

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
| /validate-changes | 2026-12-07 | ✅ Passed — stack gate clean (`origin/master..HEAD` is this PR's 3 commits only); every changeset item implemented; `## Responsibility` complete (no `TODO(inspect)`/stubs remain); `## Dependencies` untouched (gate, pump, eval serving); `## Boundaries` held; diff contains only this node's files; no unplanned deletions. Scope additions recorded above (tddy-chat-web opt-in, eval.rs classifier arms). Scoped builds/tests green (see the run notes in the TODO list) |
| /validate-tests | 2026-12-07 | ✅ Passed — 11 test files analyzed across the touched packages (the contract's 11 tests + the 5 added in green); fluent-tests compliant (Given/When/Then, intent-revealing names, one behavior per test, named helpers); no skipped/focused tests, no timing dependence, no order dependence (every reader test unregisters what it registers). One warning-level note: `answerInspectRequests.test.ts` asserts `box.width` by type rather than value — box values are engine-dependent in happy-dom, and a comment says so is worth adding if it ever confuses |
| /validate-prod-ready | 2026-12-07 | ✅ Passed — no mocks or test-only branches in production code; no TODO/FIXME added; no unused code; the reader allow-list explicitly excludes token/vault/credential stores (the four registered readers are the non-secret slices); `expect` uses in the Rust arm are pattern-guarded invariants, matching the file's existing style |
| /analyze-clean-code | 2026-12-07 | ✅ Passed — functions small (queryDom ≈ 20 lines, helpers smaller); constants over magic values; the inspect helpers live in their own `app_debug_inspect.rs` module (130 lines) keeping `app_debug.rs` at 492 production lines, under the 500 budget; the answer-glue module mirrors `answerLogRequests.ts` by design, not by duplication |

## TODO

- [x] Record initial discovery (`2026-12-06-app-debug-inspect-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Pass 2 commit 2 — contract published: surface + 6 acceptance + 5 unit tests, each failing on `TODO(inspect)` (the `tddy-daemon-rpc` acceptance test fails in n1's `TODO(windows)` setup until n1 is green)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (pre-approved by the operator 2026-12-06)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass (scoped locally: bun suites per touched package, `cargo test -p tddy-daemon-rpc --lib` and `--test app_debug_inspect_acceptance`, `cargo test -p tddy-app-debug --lib`, clippy and fmt scoped; the breadth is CI's)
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
