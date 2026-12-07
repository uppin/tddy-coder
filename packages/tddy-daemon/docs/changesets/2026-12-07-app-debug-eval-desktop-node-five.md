# 2026-12-07 — n5 `eval-desktop`: the hosted daemon receives the host's native evaluator

**Type:** Feature

Wiring only. `runtime/mount_app_debug.rs` applies `RuntimeOptions`' new
`app_debug_native_evaluator` with `AppDebug::with_native_evaluator`, so the daemon the desktop
process hosts starts an approved script in the dashboard window through the webview's own
evaluation (`#app-debug` n5). `RuntimeOptions::with_app_debug_native_evaluator` and its field
default to `None`: a non-desktop host builds no evaluator, and a desktop window's eval is then
refused by `tddy-app-debug`'s routing before the operator is asked.

Cross-package entry:
[2026-12-07-app-debug-eval-desktop-node-five](../../../docs/dev/changesets/2026-12-07-app-debug-eval-desktop-node-five.md).
