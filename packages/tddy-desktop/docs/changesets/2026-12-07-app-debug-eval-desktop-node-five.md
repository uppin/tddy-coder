# 2026-12-07 — n5 `eval-desktop`: the native evaluation adapter over `eval_with_callback`

**Type:** Feature

`src-tauri/src/app_debug_evaluator.rs` (new) is the desktop's implementation of
`tddy-app-debug`'s `AppDebugNativeEvaluator` port (`#app-debug` n5):

- `wrapper_script(run_request_id, script)` builds the JavaScript the webview evaluates: the
  approved script inside an async arrow function handed to the page hook's `runApproved`
  (`window.__tddyAppDebug`), the run id embedded as a JSON string so a quote in it cannot close
  the call, and the whole inside an IIFE whose catch returns a synchronous throw as
  `{ error: … }` rather than losing it.
- `TauriNativeEvaluator::start` evaluates that wrapper on the dashboard window `main` with
  `WebviewWindow::eval_with_callback`, which the page CSP does not govern; the callback logs the
  hand-over's own outcome only — the script's real outcome is the page's answer over the daemon's
  request path.
- `start_daemon` hands the evaluator to the embedded daemon beside the notification subscriber
  (`RuntimeOptions::with_app_debug_native_evaluator`).

Dependencies: `tddy-app-debug` (the port) and `serde_json` (the run id's JSON escaping; already
in the tree via tauri). The wdio e2e (`e2e/appDebugEval.e2e.ts`) covers the release CSP premise
and the page hook; the full daemon path needs a sign-in-capable e2e fixture (recorded in the
repo's `docs/dev/todo/`).

Cross-package entry:
[2026-12-07-app-debug-eval-desktop-node-five](../../../docs/dev/changesets/2026-12-07-app-debug-eval-desktop-node-five.md).
