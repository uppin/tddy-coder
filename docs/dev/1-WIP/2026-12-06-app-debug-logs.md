# Changeset: App debug tools — n2 `logs`: the request path, page log capture and the log mask (#app-debug 2/5)

**Date**: 2026-12-06
**Status**: 🚧 In Progress (pass 2 — green: the surface implemented, all of n2's own tests pass; validation and wrap pending)
**Type**: Feature
**Complexity**: 4 — concurrency semantics (deadlines, bounded queues, single-use answers, rate
limit), a proto addition, and two packages (`tddy-app-debug`, `tddy-client-web`) plus one tool-family
extension.

## Initial Discovery

The full codebase exploration behind this plan is in
[initial-discovery.md](./2026-12-06-app-debug-logs-initial-discovery.md): the streak's whole-work
dump, copied. State A below is distilled from it.

## Prerequisites

| Record | Verdict | Note |
|---|---|---|
| [`complexity-exec-tool-ports-stream-execute-tool.md`](../../../packages/tddy-daemon-rpc/docs/code-issues/complexity-exec-tool-ports-stream-execute-tool.md) (unclaimed) | ⚠ During | The new tools dispatch through n1's `run_locally` arm; `stream_execute_tool` gains no lines |

## Affected Packages

| Package | Change |
|---|---|
| `tddy-app-debug` (created by n1) | `RequestPump`: per-window bounded queue, per-request deadline (10 s), per-session rate limit, single-use answers matched by request id and window |
| [`tddy-service`](../../../packages/tddy-service/) | `app_debug.proto`: the `Request` variant of `AppDebugFrame` and `AnswerRequest` |
| [`tddy-tool-engine`](../../../packages/tddy-tool-engine/) | `AppDebugReadLogs`, `AppDebugGetLogLevel` and `AppDebugSetLogLevel` in n1's `app_debug_tools` module |
| [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/) | none beyond what n1's arm already routes, apart from the new names reaching the port |
| [`tddy-client-web`](../../../packages/tddy-client-web/) | `src/appDebug/logCapture.ts` (2,000-line ring buffer, `debug` + `console.*` capture, redaction), `maskControl.ts`, request answering |

## Related Feature Documentation

- This node's PRD: [PRD-2026-12-06-app-debug-logs.md](../../ft/coder/1-WIP/PRD-2026-12-06-app-debug-logs.md)
- The feature design of record: n1's PRD and changeset on `plan/app-debug-tools` (#1160)
- [local-web-dev.md](../../ft/web/local-web-dev.md): the existing browser `debug:` mask

## Summary

n2 opens the only path by which the daemon asks an attached window something and waits for its answer.
Over that path, a granted session's agent tails the window's captured DEBUG logs and reads or sets its
`debug` mask.

## Responsibility

n2 owns:
- the daemon→page **request path**: `Request` frames on n1's `AttachWindow` stream, the
  `AnswerRequest` RPC and `RequestPump` (deadlines, bounds, rate limit, single use, audit outcome
  `timed_out`);
- page log capture with its ring buffer, cursor and redaction;
- the three log tools.

## Boundaries

n2 does **not**:
- re-check eligibility, grants or the principal. It calls n1's `AppDebugGate::decide`;
- add another stream or RPC (n3, n4 and n5 reuse this path);
- evaluate scripts, read state or query the DOM;
- persist a mask a tool set. The configured mask returns on reload.

## Placement

**Streak:** `#app-debug` — n2 of 5
**Unit:** stack `windows` — position 2 of 5 (n1 · **n2** · n3 · n4 · n5)
**Base:** `plan/app-debug-tools` (n1, #1160)
**Why stacked:** its tests attach a window and pass n1's gate.

## Dependencies

What each node this PR depends on delivers that this PR consumes. Those surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `windows` (#1160) | `AppDebugGate::decide`, `WindowRegistry`, `AuditLog`, `AttachWindow` + `Availability`, the `app_debug_tools` module and its `run_locally` arm, the page attach client | sends `Request` frames to registered windows; every tool call goes through `decide` and writes through `AuditLog` | change the gate, the registry's key, the audit record shape or the attach handshake |

## Draft PR contract

Published (commit 2, pass 2):
- `app_debug.proto`: `AppDebugFrame.request = 2` (`WindowRequest { request_id, ReadLogs | GetLogLevel
  | SetLogLevel }`, named `WindowRequest` so it never clashes with `tddy_rpc::Request`), the
  `AnswerRequest` RPC (`LogLines`, `LogLevel` or `error`); regenerated `*_pb.ts`;
- `tddy-app-debug::pump`: `FrameSink`, `PumpLimits` (10 s, 16 pending per window, 10/s per session),
  `Outgoing`, `WindowAnswer`, `RequestPump::{new, open, close, send, answer, pending}` with
  `TODO(logs)` bodies; `AppDebug::pump()`; `AppDebugServiceImpl::answer_request`;
- `app_debug_tools`: `AppDebugReadLogs`, `AppDebugGetLogLevel`, `AppDebugSetLogLevel` (names and
  schemas);
- web: `logCapture.ts` (`createLogCapture`, `redactSecrets`), `maskControl.ts` (`createMaskControl`,
  `ForeignNamespaceError`), `answerLogRequests.ts` (`answerLogRequest`), and the optional `answer`
  hook on n1's `attachThisWindow` options;
- 8 acceptance tests and 12 unit tests, listed below.

**How n2 extends n1** (all additive, as planned; no n1 signature changes): a new oneof variant on
`AppDebugFrame`, a new RPC on `AppDebugService`, a private `pump` field and a `pump()` accessor on
`AppDebug`, three names in `is_app_debug_tool`, and one optional field on `AttachThisWindowOptions`.
`RequestPump` reaches a window through its own `FrameSink` seam, so its tests need nothing of n1's.

## Green wave

**Wave:** 2 of 4
**Greenable independently:** partly. `request_pump.rs` and the web tests exercise only n2's own code
and can go green on n1's surface. `app_debug_logs_acceptance.rs` runs end to end through n1's gate and
window attach, so it fails in n1's code until n1 is green (behaviour need ⇒ n1).
**Concurrent with:** none (wave 2 has only n2).
**Blocks:** n3 (`feature/app-debug/eval-browser`) and n4 (`feature/app-debug/inspect`). Both send
requests through this node's pump.

    n1 ⇒ n2      n2 ⇒ n3      n2 ⇒ n4      n3 ⇒ n5

## Scope

- [x] `Request` frames + `AnswerRequest` + `RequestPump` (10 s deadline, bounded queue, rate limit, single use)
- [x] Page log capture: `debug` namespaces and `console.*`, 2,000-line ring buffer, monotonic cursor, redaction of `v2.…` tokens and `Bearer …`
- [x] `AppDebugReadLogs`, `AppDebugGetLogLevel`, `AppDebugSetLogLevel` (`tddy:*` only, window-scoped, not persisted)
- [x] Threat-model mitigations T9 (logs part), T10, T11

## Technical Changes

### State A (after n1)

- n1's gate admits a granted session.
- Windows attach and receive `Availability` frames.
- `AppDebugListWindows` reads the registry.
- No request ever reaches a page.
- The page's `debugMask.ts` sets the mask from config, `?debug=` or `localStorage`.
- Nothing captures output.

### State B

- `RequestPump::send(window_id, RequestBody, deadline) -> Result<AnswerBody, Refusal>`: queues onto
  that window's stream and resolves on the matching `AnswerRequest` from the **same window**, or
  refuses with `timed_out`.
- A second answer to the same id is rejected.
- The page answers `ReadLogs { cursor, limit }`, `GetLogLevel` and `SetLogLevel { mask | reset }` from
  `LogCapture`.

### Delta

- **tddy-app-debug**: new `request_pump.rs`.
- **tddy-service**: proto additions.
- **tddy-tool-engine**: three tool defs + executor arms.
- **tddy-client-web**: `appDebug/logCapture.ts`, `appDebug/maskControl.ts`, request dispatch in the
  attach client.

## Implementation Milestones

- [x] Request path round-trips with deadline and bounds
- [x] Capture + redaction + cursor
- [x] Three tools end to end

## Testing Plan

Integration tests on the daemon side use an in-memory window attached through the real service, and
the page logic is tested with `bun test`. Every refusal asserts its code and its audit record.

### Acceptance tests

- [x] **Integration** `packages/tddy-app-debug/tests/request_pump.rs`:
  - `an_unanswered_request_times_out_after_its_deadline_and_is_audited_timed_out`
  - `a_window_queue_beyond_its_bound_refuses_new_requests`
  - `an_answer_is_accepted_once_and_only_from_the_window_it_was_sent_to`
- [x] **Integration** `packages/tddy-daemon-rpc/tests/app_debug_logs_acceptance.rs`:
  - `read_logs_returns_a_tddy_debug_line_logged_after_attach`
  - `set_log_level_changes_the_windows_mask_and_rejects_non_tddy_namespaces`
- [x] **Unit** `packages/tddy-client-web/src/appDebug/logCapture.test.ts`:
  - `a_daemon_token_in_a_console_line_is_redacted`
  - `the_ring_buffer_keeps_the_newest_2000_lines_with_a_monotonic_cursor`
  - `a_mask_set_by_a_tool_is_not_persisted_across_reload`

### Unit tests (6f)

- `packages/tddy-app-debug/src/pump.rs`: a window that is not open is not found; closing a window
  fails its pending requests at once; a session over its rate is refused; every request gets its own
  minted id.
- `packages/tddy-client-web/src/appDebug/maskControl.test.ts`: a foreign namespace is refused; reset
  restores the configured mask; the empty mask is accepted.
- `packages/tddy-client-web/src/appDebug/answerLogRequests.test.ts`: `ReadLogs` with limit 0 returns
  the default page; a foreign `SetLogLevel` is an error; a request without a log body is declined.
- `packages/tddy-client-web/src/appDebug/logCapture.test.ts`: namespaces seen, nothing captured
  outside start/stop; a clean line is stored verbatim.

## Decisions & Trade-offs

Inherits the feature decisions D1–D10 from n1's PRD (#1160).
- **Answers are accepted only from the window the request went to.** A different window attached by
  the same user cannot answer for it.
- **The mask a tool sets is window-scoped and not persisted.**

## Technical Debt & Production Readiness

## Technical Debt & Production Readiness

- The daemon bounds neither the size nor the shape of a page's `AnswerRequest` body — recorded as
  [`docs/dev/todo/2026-12-06-app-debug-n2-page-answer-size-bound.md`](../../todo/2026-12-06-app-debug-n2-page-answer-size-bound.md).
- Redaction is scoped to daemon token shapes (`v2.…`) and `Bearer …` values, as the PRD specifies;
  other secret shapes pass through. Widening the scope is a separate decision, not this node's.

## Refactoring Needed

### From /ft-dev (acceptance test creation)
### From /red (TDD red phase)
### From /validate-changes
### From /validate-tests
- 6 INFO findings recorded by the run, left as the approved tests wrote them: the `Recording` helper
  in `pump.rs`'s test module could expose `request_ids()` like the acceptance file's; the rate test
  spells out `PumpLimits` fields the sibling test collapses with `..PumpLimits::default()`; the
  window/session fixtures `"w"`/`"s"` carry no meaning; `answerLogRequests.test.ts` builds proto
  requests inline three times and narrows with an inline type guard; the mask-reload test lives in
  `logCapture.test.ts` where the changeset's test list places it (plan and code agree; the file
  subject disagrees).
### From /validate-prod-ready
- The two warnings that code could fix were fixed in this PR (strict arg parsing; `limits()`
  removed). The remaining warning is the answer-size bound above.
### From /analyze-clean-code
- All function-extraction and file-split findings **deferred by operator instruction** — see
  [`docs/dev/todo/2026-12-06-app-debug-n2-function-extractions-deferred.md`](../../todo/2026-12-06-app-debug-n2-function-extractions-deferred.md).
  The oversized-file alert is the generated `tddy-rust-typescript-tests/gen/app_debug_pb.ts`
  (423 → 720 lines), which `buf generate` owns and the drift gate rewrites; it is never split.

## Validation Results

| Validation | Last Run | Status |
|---|---|---|
| /validate-changes | 2026-12-06 | ✅ Passed — stack gate clean (`origin/plan/app-debug-tools..HEAD` is this PR's 3 commits only), diff holds only this PR's files across tddy-app-debug, tddy-service, tddy-tool-engine, tddy-daemon-rpc (dispatch only, `stream_execute_tool` untouched), tddy-client-web, generated pb; no deletions, no leftover stubs, boundaries respected |
| /validate-tests | 2026-12-06 | ✅ Passed with fixes applied — 24 tests analysed, 0 critical; 2 warnings fixed in this PR (the five unbounded `yield_now` poll loops in the pump tests are now bounded by a 1 s `tokio::time::timeout`, and the three non-timeout refusal tests now assert their audit record per the Testing Plan); 6 INFO items cosmetic, left as the approved tests wrote them |
| /validate-prod-ready | 2026-12-06 | ✅ Ready (0 blockers, warnings resolved or recorded) — no mock code, no debug output, no TODO/FIXME markers; the silent arg coercions in the daemon dispatch are now strict (`invalid_argument`), the unused `RequestPump::limits()` is removed; the page-answer size bound is recorded debt (see `docs/dev/todo/2026-12-06-app-debug-n2-page-answer-size-bound.md`) |
| /analyze-clean-code | 2026-12-06 | ⚠️ F — 4 must-refactor function extractions introduced here and 2 pre-existing ones **deferred by operator instruction** (no restructuring in this run): `docs/dev/todo/2026-12-06-app-debug-n2-function-extractions-deferred.md`; `pump.rs` sits at ~430 production lines (under the 500 budget); the only file over budget in the diff is the **generated** `tddy-rust-typescript-tests/gen/app_debug_pb.ts` (423 → 720), which the drift gate regenerates and which is never split |

## TODO

- [x] Record initial discovery (`2026-12-06-app-debug-logs-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Pass 2 commit 2 — contract published: surface + 8 acceptance + 12 unit tests, each failing on `TODO(logs)` (the 2 `tddy-daemon-rpc` acceptance tests fail in n1's `TODO(windows)` setup until n1 is green)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (pre-approved by the operator 2026-12-06)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass (tddy-app-debug, tddy-tool-engine, tddy-client-web `bun test src/appDebug`; `tddy-daemon-rpc` and `tddy-daemon` verified by `cargo check` only, their tests left to CI by operator instruction)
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
