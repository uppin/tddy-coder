# 2026-12-07 — n5 `eval-desktop`: the native evaluator port, the eval site, and the pump returns what it minted

**Type:** Feature

- **`native.rs` (new)** — `AppDebugNativeEvaluator::start(run_request_id, script)`, the port the
  host application's native webview evaluation implements (`#app-debug` n5); `EvalSite`
  (`InPage` / `Native` / `Unavailable`) and `eval_site(target, has_native_evaluator)`: a browser
  tab runs its approved script in the page whatever the host holds, a desktop window runs it
  through the native evaluation when the daemon has one, and a desktop window without one is
  `Unavailable` — never sent an in-page run. `AppDebug::with_native_evaluator` and
  `native_evaluator()` are a builder and an accessor, not a new `AppDebugParts` field, so n1's
  symbol is unchanged.
- **`eval.rs`** — `run_eval` routes by the window's target before the operator is asked: a desktop
  window without a native evaluator is refused `failed_precondition` up front; the native run
  phase dispatches the `RunApprovedEval` request first (the page records the run), starts the
  script through the evaluator under the run's minted request id, and awaits the page's answer
  over the pump. A start that failed is audited `refused` and refused
  `failed_precondition`, naming the reason; the pending run is left to its deadline.
- **`pump.rs`** — `send_with_deadline` returns the request as the window received it, its id
  minted, alongside the answer, and splits into crate-private `dispatch_outgoing` +
  `await_answer` for the native phase's dispatch-then-start-then-await ordering. This fixes
  n3's lost-id defect (merged in #1162, flagged to the orchestrator): `eval.rs`'s `send` helper
  handed the pump a clone and returned the un-minted original, so the run phase named an empty
  `approval_request_id` and the page's runner could never bind a run to its approval. The
  approval phase's behaviour is unchanged; a unit test pins the return.

Tests: `native.rs`'s three site tests (from the contract), `eval_routing.rs` (added in green —
the native path end to end with the page answered by the test, and the no-evaluator refusal
before the operator is asked), and the pump's minted-return test. All suites green.

Cross-package entry:
[2026-12-07-app-debug-eval-desktop-node-five](../../../docs/dev/changesets/2026-12-07-app-debug-eval-desktop-node-five.md).
