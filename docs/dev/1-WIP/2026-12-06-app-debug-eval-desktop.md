# Changeset: App debug tools — n5 `eval-desktop`: approved scripts run in the Tddy Desktop webview (#app-debug 5/5)

**Date**: 2026-12-06
**Status**: 🚧 In Progress (pass 2 — planning docs committed; surface + failing tests pending a build slot)
**Type**: Feature
**Complexity**: 3 — one adapter seam (Tauri `eval_with_callback`) behind a port handed to the hosted
daemon, plus target-dependent routing.

## Initial Discovery

The full codebase exploration behind this plan is in
[initial-discovery.md](./2026-12-06-app-debug-eval-desktop-initial-discovery.md): the streak's
whole-work dump, copied. Exploration 4 there records the Tauri 2.12.5 `eval_with_callback` API.

## Affected Packages

| Package | Change |
|---|---|
| `tddy-app-debug` (created by n1) | `AppDebugNativeEvaluator` port; `AppDebugEval` on a `desktop` target starts the script through it instead of answering in-page |
| [`tddy-desktop`](../../../packages/tddy-desktop/) | `src-tauri/src/app_debug_evaluator.rs`: the adapter over `WebviewWindow::eval_with_callback` on window `main`, handed to the hosted daemon at startup like the notification subscriber |
| [`tddy-daemon`](../../../packages/tddy-daemon/) | wiring: `RuntimeOptions` accepts the evaluator (embedded only) |

## Related Feature Documentation

- This node's PRD: [PRD-2026-12-06-app-debug-eval-desktop.md](../../ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-desktop.md)
- The feature design of record: n1's PRD on `plan/app-debug-tools` (#1160), § Capability matrix
- [tddy-desktop-tauri.md](../../ft/desktop/tddy-desktop-tauri.md): CSP, IPC, ACL

## Summary

`AppDebugEval` also works in the Tddy Desktop webview, and the release CSP keeps `script-src 'self'`.
After the operator approves in the window, the native webview evaluation *starts* the script inside
the page's `runApproved` (n3), and the page answers the settled value over n2's path. So awaited
results come back exactly as they do in a browser tab.

## Responsibility

n5 owns the `AppDebugNativeEvaluator` port, the Tauri adapter, its wiring into the hosted daemon, and
the routing of `AppDebugEval` by target.

## Boundaries

n5 does **not**:
- change the approval phase, the `AppDebugEval` schema or `runApproved` (n3);
- answer results itself (the page does, through n2);
- add a Tauri command or capability;
- touch the CSP;
- enable devtools.

## Placement

**Streak:** `#app-debug` — n5 of 5
**Unit:** stack `windows` — position 5 of 5 (n1 · n2 · n3 · n4 · **n5**)
**Base:** `feature/app-debug/inspect` (n4)
**Why stacked:** it reuses n3's approval phase, tool and `runApproved`. It sits above n4 only because a
registered stack is linear (flattening cost: it cannot merge before n4).

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `windows` (#1160) | gate, registry (target attested by transport), audit | the `desktop` target routes eval here | change how the target is attested |
| n2 `logs` | request path | the page's settled answer arrives over it | add an answer path |
| n3 `eval-browser` | approval phase, `AppDebugEval`, `runApproved` | the native wrapper calls `runApproved(request_id, fn)` | change the approval or the tool schema |
| n4 `inspect` | (nothing consumed; ancestor only by linearisation) | — | — |

## Draft PR contract

Published (commit 2, pass 2):
- `tddy-app-debug::native`: `AppDebugNativeEvaluator::start(run_request_id, script)`, `EvalSite`
  (`InPage` / `Native` / `Unavailable`) and `eval_site(target, has_native_evaluator)`;
  `AppDebug::with_native_evaluator` and `native_evaluator()`. These are a builder and an accessor, not
  a new `AppDebugParts` field, because a new field would change n1's symbol.
- `tddy-daemon`: `RuntimeOptions::with_app_debug_native_evaluator` and its field (consumed in `build`
  at green: `TODO(eval-desktop)`).
- `tddy-desktop`: `app_debug_evaluator.rs` (`TauriNativeEvaluator`, `wrapper_script`, `PAGE_HOOK`);
  `tddy-app-debug` added as a dependency (a workspace crate).
- `tddy-client-web` `appDebug/nativeEvalHook.ts`: `installNativeEvalHook(target, runner, answer)`,
  `NATIVE_EVAL_HOOK` (`window.__tddyAppDebug`).
- **Refined by pass 2:** following n3's two-request approval, the native call starts the script under
  the `RunApprovedEval` request id. The page's `runApproved` refuses any other id.
- 2 acceptance and 7 unit tests, listed below.

## Green wave

**Wave:** 4 of 4
**Greenable independently:** no. It needs n3's approval phase and `runApproved` (⇒ n3).
**Concurrent with:** none.
**Blocks:** none.

    n1 ⇒ n2      n2 ⇒ n3      n2 ⇒ n4      n3 ⇒ n5

## Scope

- [ ] `AppDebugNativeEvaluator::start(request_id, script)` and its Tauri adapter on window `main`
- [ ] Wiring into the embedded daemon; a non-desktop daemon has no evaluator, and a desktop target without one refuses
- [ ] The desktop rows of the capability matrix (macOS WKWebView, Linux WebKitGTK); Windows stays "not shipped"

## Technical Changes

### State A (after n3)

- Browser tabs evaluate approved scripts in the page.
- A desktop window would refuse: in-page `AsyncFunction` is blocked by the release CSP
  (`script-src 'self'`).
- Tauri's `eval_with_callback` is available but unused.

### State B

- For a `desktop` target, after approval, the daemon calls `evaluator.start(request_id, script)`.
- The adapter runs `eval_with_callback` with a wrapper that calls
  `appDebug.runApproved(request_id, async () => { <script> })`. The callback reports only whether the
  start succeeded, and a synchronous throw comes back as a value.
- The page answers the settled value through `AnswerRequest`.

### Delta

- **tddy-app-debug**: the port + routing.
- **tddy-desktop**: the adapter.
- **tddy-daemon**: `RuntimeOptions` wiring.

## Implementation Milestones

- [ ] Port + routing
- [ ] Tauri adapter + wiring
- [ ] wdio e2e under the release CSP

## Testing Plan

### Acceptance tests

- [ ] **Unit** `packages/tddy-desktop/src-tauri/src/app_debug_evaluator.rs`:
  - `the_wrapper_returns_a_thrown_error_as_a_value`
- [ ] **Unit** `packages/tddy-app-debug/src/native.rs`:
  - `a_desktop_target_routes_eval_to_the_native_evaluator` (moved here from the desktop crate:
    routing is the daemon's decision, `eval_site`).
- [ ] **E2E (wdio)** `packages/tddy-desktop/e2e/appDebugEval.e2e.ts` ⚠️ **written, not run locally**
  (needs `bun run e2e`, a wdio build of the app):
  - the release CSP blocks in-page evaluation;
  - the page exposes the hook the native wrapper calls, which settles an awaiting function.
  - The full daemon path (sign-in, a granted session, the agent's `AppDebugEval`, the Run click) needs
    an e2e fixture that can sign in. Today the harness reaches only the start of GitHub sign-in, so
    that path is a TODO below.

### Unit tests (6f)

- `packages/tddy-desktop/src-tauri/src/app_debug_evaluator.rs`: the wrapper hands the script to
  `runApproved` as an async function; a run id is embedded as a JSON string.
- `packages/tddy-app-debug/src/native.rs`: a browser tab runs its approved script itself whatever the
  host; a desktop window without a native evaluator is never sent an in-page run.
- `packages/tddy-client-web/src/appDebug/nativeEvalHook.test.ts`: the hook runs an awaiting function
  and answers its settled value; it answers the runner's refusal for an unapproved run; uninstalling
  removes the global.

## Decisions & Trade-offs

Inherits D1–D10 from n1's PRD (#1160): D10 (awaited results on both targets) in particular.
- **Native evaluation, not `unsafe-eval`.** Loosening the release CSP would let anything injected into
  the page evaluate code.

## Technical Debt & Production Readiness

- **TODO(eval-desktop)**: the wdio e2e covers the CSP premise and the page hook only. An end-to-end of
  an agent's `AppDebugEval` through the daemon to the native evaluator needs a sign-in-capable e2e
  fixture (`packages/tddy-desktop/e2e/fixtures/e2e.daemon.yaml` has none).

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

- [x] Record initial discovery (`2026-12-06-app-debug-eval-desktop-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Pass 2 commit 2 — contract published: surface + 2 acceptance + 7 unit tests failing on `TODO(eval-desktop)`; the wdio e2e (2 tests) is written but not run locally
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
