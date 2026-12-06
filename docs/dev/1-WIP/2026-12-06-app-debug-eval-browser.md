# Changeset: App debug tools — n3 `eval-browser`: scripts run in a browser tab after the operator approves them there (#app-debug 3/5)

**Date**: 2026-12-06
**Status**: 🚧 In Progress (pass 2 — planning docs committed; surface + failing tests pending a build slot)
**Type**: Feature
**Complexity**: 4 — security semantics (approval, deny-by-default, timeout, framing) across the daemon,
three web packages and the served page's headers in `tddy-coder`.

## Initial Discovery

The full codebase exploration behind this plan is in
[initial-discovery.md](./2026-12-06-app-debug-eval-browser-initial-discovery.md): the streak's
whole-work dump, copied. State A below is distilled from it.

## Affected Packages

| Package | Change |
|---|---|
| `tddy-app-debug` (created by n1) | the **approval phase** of a request: approval deadline 60 s, one pending eval per window, the full script + SHA-256 in the audit |
| [`tddy-service`](../../../packages/tddy-service/) | `app_debug.proto`: eval request/answer bodies and the approval outcome |
| [`tddy-tool-engine`](../../../packages/tddy-tool-engine/) | `AppDebugEval` schema + executor arm |
| [`tddy-coder`](../../../packages/tddy-coder/) | `web_server.rs`: `Content-Security-Policy: frame-ancestors 'none'` and `X-Frame-Options: DENY` on the served bundle |
| [`tddy-client-web`](../../../packages/tddy-client-web/) | `src/appDebug/evalRunner.ts`: `runApproved(request_id, fn)` runs an approved async function and answers the settled value |
| [`tddy-web`](../../../packages/tddy-web/) | the approval modal (`AppDebugEvalApproval`) |

## Related Feature Documentation

- This node's PRD: [PRD-2026-12-06-app-debug-eval-browser.md](../../ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-browser.md)
- The feature design of record: n1's PRD on `plan/app-debug-tools` (#1160), § Eval approval, threats T7 and T8

## Summary

`AppDebugEval` runs a script in a browser tab only after the operator clicks **Run** in that tab. The
script runs as an async function, and the settled value or the error comes back.

## Responsibility

n3 owns:
- the approval phase (prompt, Deny default, 60 s, one pending per window, top-level only);
- the `AppDebugEval` schema and its executor arm;
- the page's `runApproved`, which n5 reuses;
- browser in-page execution;
- the full-script audit;
- the served page's frame-blocking headers.

## Boundaries

n3 does **not**:
- evaluate in the Tddy Desktop webview (n5);
- add a second request path (it uses n2's);
- change the desktop CSP;
- re-check the gate (it calls n1's `decide`).

## Placement

**Streak:** `#app-debug` — n3 of 5
**Unit:** stack `windows` — position 3 of 5 (n1 · n2 · **n3** · n4 · n5)
**Base:** `feature/app-debug/logs` (n2)
**Why stacked:** its requests travel through n2's pump, past n1's gate.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `windows` (#1160) | gate, window registry, audit, attach client | `decide` before every eval; the audit records the script | change the gate or the audit shape |
| n2 `logs` | `Request` frames, `AnswerRequest`, `RequestPump` | an eval is a request with an approval phase before its answer | add another stream or RPC, or change the pump's deadline semantics other than adding the approval phase |

## Draft PR contract

Published (commit 2, pass 2):
- **The approval phase is two requests on n2's path**, each single-use, as pass 2 found it must be: a
  request is answered once (n2), so one request cannot carry both the decision and the result.
  `WindowRequest.approve_eval` (`ApproveEval { script, session_id, session_name, project_id,
  principal }`) is answered with `EvalApproval { approved }`; only when approved does
  `WindowRequest.run_approved_eval` (`RunApprovedEval { approval_request_id }`) follow, answered with
  `EvalResult { value_json | error }`. Regenerated `*_pb.ts`.
- `tddy-app-debug::eval`: `run_eval(tools, admitted, EvalCall)`, `APPROVAL_DEADLINE` (60 s),
  `RUN_DEADLINE` (10 s), `RESULT_CAP_BYTES` (64 KiB); `RequestPump::send_with_deadline`, a new method,
  because adding a field to n2's `PumpLimits` would change n2's symbol.
- `app_debug_tools`: `AppDebugEval` (`window_id`, `script` ≤ 16 KiB).
- `tddy-coder` `web_server.rs`: a `TODO(eval-browser)` marking where the frame headers go.
- web: `tddy-client-web` `appDebug/evalRunner.ts` (`createEvalRunner`: `approve`, `expectRun`,
  `runApproved`, `runApprovedScript`; `EVAL_RESULT_CAP`), exported as `tddy-client-web/appDebug/*`;
  `tddy-web` `components/appDebug/AppDebugEvalApproval.tsx` (props + test ids, renders nothing yet).
- 11 acceptance and 6 unit tests, listed below.

## Green wave

**Wave:** 3 of 4
**Greenable independently:** partly. The runner, the prompt, the frame headers and `eval_calls.rs`
exercise only n3's own code. `app_debug_eval_acceptance.rs` runs end to end, so it fails in n1's
`TODO(windows)` setup until n1 and n2 are green (behaviour needs ⇒ n2 ⇒ n1).
**Concurrent with:** n4 (`feature/app-debug/inspect`).
**Blocks:** n5 (`feature/app-debug/eval-desktop`), which reuses the approval phase, `AppDebugEval` and
`runApproved`.

    n1 ⇒ n2      n2 ⇒ n3      n2 ⇒ n4      n3 ⇒ n5

## Scope

- [ ] Approval modal: full script, session, project, principal, warning; Deny focused; 60 s ⇒ denied; one pending per window; framed ⇒ auto-deny
- [ ] `AppDebugEval` in a browser tab: async function body, settled value or error, 64 KiB result cap, 10 s after Run
- [ ] `runApproved(request_id, fn)` accepts only an approved, pending request id
- [ ] Audit: full script + SHA-256, approval decision and time
- [ ] Served page: `frame-ancestors 'none'` + `X-Frame-Options: DENY`
- [ ] Threat-model mitigations T7, T8, T11 (eval part)

## Technical Changes

### State A (after n2)

- Requests reach windows and are answered under deadlines.
- No request needs operator approval, and nothing evaluates code.
- The daemon-served page sends no security headers and can be framed.

### State B

- An eval request carries an approval phase. The window shows the modal and answers `approved` or
  `denied`. The pump enforces the 60 s approval deadline and then the 10 s execution deadline.
- On approval, `runApproved` runs `new AsyncFunction(script)` in the page and answers the settled
  value (JSON, capped) or the error.
- `web_server.rs` adds the two headers to every response of the bundle.

### Delta

- **tddy-app-debug**: approval phase.
- **tddy-service**: proto bodies.
- **tddy-tool-engine**: `AppDebugEval`.
- **tddy-coder**: headers.
- **tddy-client-web**: `evalRunner.ts`.
- **tddy-web**: modal.

## Implementation Milestones

- [ ] Approval phase + modal
- [ ] Browser eval with awaited results
- [ ] Frame headers

## Testing Plan

### Acceptance tests

- [ ] **Component** `packages/tddy-web/cypress/component/AppDebugEvalApproval.cy.tsx`:
  - shows the script, the session and the warning;
  - Deny is focused;
  - Run runs it;
  - Deny refuses it;
  - 60 s refuses it (clock);
  - a framed mount auto-denies.
  - ("A second eval is refused while one waits" is the runner's rule, not the prompt's: it moved to
    `evalRunner.test.ts` as a unit test.)
- [ ] **Integration** `packages/tddy-daemon-rpc/tests/app_debug_eval_acceptance.rs`:
  - `an_eval_returns_only_after_the_window_approves_it`
  - `an_eval_that_awaits_returns_its_settled_value_and_a_rejection_as_an_error`
  - `a_denied_eval_is_refused_and_audited_with_the_full_script_and_its_hash`
- [ ] **Unit** `packages/tddy-client-web/src/appDebug/evalRunner.test.ts`:
  - `run_approved_refuses_a_request_id_that_is_not_an_approved_pending_eval`
- [ ] **Integration** `packages/tddy-coder/tests/web_server_frame_headers.rs`:
  - `the_served_dashboard_forbids_framing`

### Unit tests (6f)

- `packages/tddy-app-debug/tests/eval_calls.rs`: a script over 16 KiB is refused before the operator
  is asked; an eval on a window that never attached is not found.
- `packages/tddy-client-web/src/appDebug/evalRunner.test.ts`: a framed window denies without asking;
  a second prompt is refused while one waits; an awaiting script settles and a rejection reports its
  message; a result over the cap is an error.

## Decisions & Trade-offs

Inherits D1–D10 from n1's PRD (#1160): D2 (per-call approval) and D10 (awaited results) in particular.
- **The modal says plainly that the script runs with the operator's sign-in.** Approving is granting
  operator authority for that script (threat T7).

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

- [x] Record initial discovery (`2026-12-06-app-debug-eval-browser-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Pass 2 commit 2 — contract published: surface + 11 acceptance + 6 unit tests, each failing on `TODO(eval-browser)` or on the missing headers (the 3 `tddy-daemon-rpc` acceptance tests fail in n1's `TODO(windows)` setup until n1 is green)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (pre-approved by the operator 2026-12-06)
- [x] TDD Red — write failing unit/integration tests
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
