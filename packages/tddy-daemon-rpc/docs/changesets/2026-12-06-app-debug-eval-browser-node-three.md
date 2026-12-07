# 2026-12-06 — n3 `eval-browser`: the `AppDebugEval` serving on the exec-tool handler

**Type:** Feature

The exec-tool handler serves `AppDebugEval` (`#app-debug` n3), in its own module
(`exec_tool/app_debug_eval.rs`, added so `app_debug.rs` stays under the 500-production-line
budget):

- The call names its window into the gate like the log tools do, so the gate weighs the window's
  ownership; a missing or non-string `script` is `invalid_argument` ahead of serving, audited
  `refused`, like a `SetLogLevel` without a mask.
- The admitted eval is served **on the handler, not through the port**: its approval phase refuses
  with a class — `permission_denied` for a denial, `unavailable` for an unanswered prompt — and the
  exec-tool surface returns that class as the RPC's own status, the way the gate's refusals already
  do; the port's bare-reason error cannot carry it. `run_the_eval` hands the call to
  `tddy_app_debug::run_eval` with the session's display name, answers a settled value as the tool's
  JSON result, and a script that threw or rejected as the tool's error — an eval outcome, not a
  refusal.
- A log question answered with an eval answer (`EvalApproval` / `EvalResult` where a log answer was
  asked for) is refused and audited, never misread.
