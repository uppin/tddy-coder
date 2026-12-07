# 2026-12-07 — n5 `eval-desktop`: an approved script runs in the Tddy Desktop webview through the native evaluation

**Type:** Feature

Node n5 (`eval-desktop`) of the `#app-debug` streak: `AppDebugEval` also works in the Tddy Desktop
webview, and the release CSP keeps `script-src 'self'`. After the operator approves in the window,
the host's native webview evaluation *starts* the script inside the page's `runApproved` (n3) under
the `RunApprovedEval` request id, and the page answers the settled value over n2's path exactly as a
browser tab does (D10). Feature design of record:
[App debug tools](../../ft/coder/app-debug-tools.md) (§ Desktop eval, D10, T7).

## The surface (published as the draft contract, commit 2)

- `packages/tddy-app-debug/src/native.rs`: `AppDebugNativeEvaluator::start(run_request_id, script)`
  (the host's native webview evaluation), `EvalSite` (`InPage` / `Native` / `Unavailable`) and
  `eval_site(target, has_native_evaluator)`; `AppDebug::with_native_evaluator` and
  `native_evaluator()` — a builder and an accessor, not a new `AppDebugParts` field, so n1's symbol
  is unchanged.
- `packages/tddy-daemon/src/runtime.rs`: `RuntimeOptions::with_app_debug_native_evaluator` and its
  field.
- `packages/tddy-desktop/src-tauri`: `app_debug_evaluator.rs` (`TauriNativeEvaluator`,
  `wrapper_script`, `PAGE_HOOK`); `tddy-app-debug` and `serde_json` (already in the tree) added as
  dependencies.
- `packages/tddy-client-web/src/appDebug/nativeEvalHook.ts`: `installNativeEvalHook(target, runner,
  answer)` and `NATIVE_EVAL_HOOK` (`window.__tddyAppDebug`).

## The implementation

- **Routing (`tddy-app-debug/src/eval.rs`)**: `run_eval` reads the window's target from the
  registry and picks the site before the operator is asked. A browser tab runs its approved script
  in the page unchanged; a desktop window with a native evaluator takes the native run phase —
  the `RunApprovedEval` request is dispatched to the page first, then the evaluator starts the
  script under the run's minted request id, and the daemon awaits the page's answer over the pump;
  a desktop window on a daemon without a native evaluator is refused `failed_precondition` — an
  approval for a script that cannot run is a prompt clicked for nothing, and the page is never sent
  an in-page run its CSP would block.
- **The pump now returns what it minted (`tddy-app-debug/src/pump.rs`)**:
  `send_with_deadline` returns the request as the window received it, its id minted, alongside the
  answer, and splits into crate-private `dispatch_outgoing` + `await_answer` for the native run
  phase's dispatch-then-start-then-await ordering. This also **fixes n3's lost-id defect** (merged
  in #1162, flagged to the orchestrator): `eval.rs`'s `send` helper handed the pump a clone and
  returned the un-minted original, so the run phase named an empty `approval_request_id` and the
  page's runner could never bind a run to the approval its prompt had approved — although the
  helper's own doc comment already promised the minted request. The approval phase's behaviour —
  deadlines, refusals, auditing — is unchanged.
- **The Tauri adapter (`tddy-desktop/src-tauri/src/app_debug_evaluator.rs`)**: `wrapper_script`
  wraps the approved script in an async arrow function handed to
  `window.__tddyAppDebug.runApproved(<JSON-escaped run id>, …)`, whole inside an IIFE whose catch
  returns a synchronous throw as `{ error: … }`; `TauriNativeEvaluator::start` evaluates it with
  `eval_with_callback` on window `main`, logging the hand-over's own outcome only.
- **Wiring**: `tddy-daemon`'s `build_app_debug` applies `RuntimeOptions`' evaluator with
  `AppDebug::with_native_evaluator`; `tddy-desktop`'s `start_daemon` hands `TauriNativeEvaluator`
  over beside the notification subscriber. A non-desktop host passes none.
- **The page hook (`tddy-client-web/src/appDebug/nativeEvalHook.ts`)**:
  `installNativeEvalHook` installs `window.__tddyAppDebug` whose `runApproved` routes through the
  window's eval runner (which refuses every run id that is not an approved, pending run) and hands
  the settled outcome to the answerer; the uninstall function removes the global.

## Tests

The contract's tests, all green: the three `eval_site` tests, the three wrapper tests, the three
hook tests (`bun test`), plus two unit tests added in green pinning the routing end to end
(`tddy-app-debug/tests/eval_routing.rs`: the native evaluator starts the approved script under the
`RunApprovedEval` frame's request id and the page's answer over the pump is returned; a desktop
window without an evaluator is refused and never asked), and one pump unit test pinning that the
send returns the minted request. The wdio e2e (`appDebugEval.e2e.ts`, 2 tests: the release CSP
blocks in-page evaluation; the hook settles an awaiting function) is written but not run locally —
the full daemon path needs a sign-in-capable e2e fixture, recorded in
`docs/dev/todo/2026-12-06-app-debug-n5-desktop-eval-e2e.md`.

## Deferrals

- **The full-path e2e** — see the `docs/dev/todo/` entry above.
- **`packages/tddy-desktop/src-tauri/src/lib.rs` grew 503 → 510 production lines** (the wiring
  call; the node's own code lives in the sibling module `app_debug_evaluator.rs`) — recorded in
  `packages/tddy-desktop/docs/code-issues/oversized-file-lib.md`, deferred with the #bounds sweep
  node.
