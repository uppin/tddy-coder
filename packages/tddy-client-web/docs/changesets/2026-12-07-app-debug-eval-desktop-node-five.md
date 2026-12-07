# 2026-12-07 — n5 `eval-desktop`: the page hook the desktop's native evaluation calls

**Type:** Feature

`src/appDebug/nativeEvalHook.ts` (new) — `installNativeEvalHook(target, runner, answer)` installs
`window.__tddyAppDebug` (`NATIVE_EVAL_HOOK`) while the window is attached, whose `runApproved`
routes through the window's eval runner and hands the settled outcome to the answerer; the
uninstall function removes the global (`#app-debug` n5).

The hook is a thin door: the runner refuses every run id that is not an approved, pending run, so
the hook grants nothing a page script could not already do — and it is the only way the desktop's
native evaluation (which the page CSP does not govern) starts an approved script inside the page.

Three unit tests in `nativeEvalHook.test.ts` pin the route, the refusal answer and the uninstall.

Cross-package entry:
[2026-12-07-app-debug-eval-desktop-node-five](../../../docs/dev/changesets/2026-12-07-app-debug-eval-desktop-node-five.md).
