# 2026-12-06 — App debug tools — n3 `eval-browser`: a script runs in a browser tab after the operator approves it there

**Type:** Feature

Node n3 of the `#app-debug` streak (#1162, on n2's #1161) ships the approval-gated script
evaluation: a granted session's agent evaluates a script in the operator's browser tab, and the
script runs only after the operator clicks **Run** in that tab (D2, threat T7). Feature doc:
[app-debug-tools.md](../../ft/coder/app-debug-tools.md).

## What this node delivers

- **`tddy-service`**: `app_debug.proto` gains the eval's two request bodies and answers —
  `WindowRequest.approve_eval` (`ApproveEval`: script, session id and name, project id, principal)
  answered `EvalApproval { approved }`, then `WindowRequest.run_approved_eval`
  (`RunApprovedEval { approval_request_id }`) answered `EvalResult` (`value_json | error`); both
  generated `*_pb.ts` files regenerated. The approval phase is **two requests on n2's path, each
  single-use**, because a request is answered once — one request cannot carry both the decision and
  the result.
- **`tddy-app-debug`**: the approval phase (`src/eval.rs`) and its deadlines.
  `run_eval(tools, admitted, EvalCall)` refuses an oversized script (`SCRIPT_CAP_BYTES`, 16 KiB)
  before the operator is asked, asks the window with `ApproveEval` under `APPROVAL_DEADLINE` (60 s;
  the pump's timeout counts as a denial), and — only when approved — runs the script the page holds
  via `RunApprovedEval` naming the approval's own minted request id, under `RUN_DEADLINE` (10 s).
  A result over `RESULT_CAP_BYTES` (64 KiB) is refused, never truncated. A denial is audited
  `denied` and refused `permission_denied`; a settled error is the tool's error, audited `failed`;
  a value is audited `completed`. The eval never re-decides the gate; the pump audits its own
  refusals. `RequestPump::send_with_deadline` is the eval's per-phase deadline — a new method,
  because a new field on n2's `PumpLimits` would change n2's symbol; `send` delegates to it.
  `SessionFacts` (`sessions.rs`) gains the session's display name — the `.session.yaml`
  `display_name`, or the session id when it carries none — so the prompt names the session that
  asks. [architecture.md](../../packages/tddy-app-debug/docs/architecture.md).
- **`tddy-daemon-rpc`**: the exec-tool handler serves `AppDebugEval` on itself, in its own module
  (`exec_tool/app_debug_eval.rs`). The call names its window into the gate like the log tools do
  (condition 6 weighs it), a missing or non-string `script` is `invalid_argument` ahead of serving,
  audited `refused`, like a `SetLogLevel` without a mask. The eval is served on the handler, **not**
  through the port: its approval phase refuses with a class — `permission_denied` for a denial,
  `unavailable` for an unanswered prompt — and the exec-tool surface returns that class as the
  RPC's own status, the way the gate's refusals already do; the port's bare-reason error cannot
  carry it. A log question answered with an eval answer is refused and audited, never misread.
- **`tddy-tool-engine`**: the `AppDebugEval` name and schema (`window_id`, `script` ≤ 16 KiB).
- **`tddy-coder`**: `web_server.rs` answers every response with
  `Content-Security-Policy: frame-ancestors 'none'` and `X-Frame-Options: DENY` — the bundle, the
  SPA routes, `/api/config` and `/rpc` — so a hostile page cannot frame an eval prompt into
  invisible clicks (threat T8).
- **`tddy-client-web`**: `appDebug/evalRunner.ts` (`createEvalRunner` — `approve` asks the operator
  unless the window is framed, which denies at once, and refuses a second prompt while one waits;
  `expectRun` records a `RunApprovedEval` for an approved prompt; `runApproved` is the only way
  code runs, refusing a request id that is not an approved, pending run, exactly once, settling the
  value as JSON or the error by its message, and answering an over-`EVAL_RESULT_CAP` (64 KiB)
  result as an error naming the cap; `runApprovedScript` compiles the approved script as an async
  function body the browser runs — Tddy Desktop's native evaluation (n5) calls `runApproved` with
  the function it compiled outside the page's CSP), and `appDebug/AppDebugEvalApproval.tsx` (the
  approval prompt: the full script, the session and project asking, the principal, the sign-in
  warning; Deny focused; 60 s without a decision is a denial; renders only in a top-level window),
  both exported through the new `tddy-client-web/appDebug` barrel.

## Decisions at green (2026-12-07)

The implementer's calls at green, made without an operator decision — each stands until the
operator reviews the PR:

- The approval modal lives in **`tddy-client-web`**, beside the eval runner it serves — not in
  `tddy-web` as the planning draft first placed it. The forcing constraint is `tddy-web`'s own
  `wiringBoundary.test.ts`, which holds no feature component outside `*AppPage.tsx`, and the
  feature's page-side code is `tddy-client-web`'s; the placement is the implementer's choice,
  **pending operator review** of this PR. The test ids, props and behaviour are the contract's,
  unchanged; the cypress spec mounts it through the `tddy-client-web/appDebug` barrel.
- A script that settles to an error is the **eval's outcome, not a refusal**: audited `failed`,
  returned as the tool's error message — the eval ran, and its answer is the script's.
- A settled value over the 64 KiB cap is refused at the daemon (`failed_precondition`, naming the
  cap) even though the page enforces the cap itself: the daemon never truncates and never trusts
  the page's own bound.
- The daemon-side "one pending eval per window" needs no daemon state: the approval and run are
  sequential within one call, and a concurrent second eval is refused by the page's runner (one
  approval at a time), which is where the rule belongs.

## Deferred restructuring

Deferred under the operator's standing instruction for this node: **no restructuring, no file
splits — keep new code in new modules and record deferrals instead.**

- The eval serving lives in its own module (`exec_tool/app_debug_eval.rs`, added at green) rather
  than growing `exec_tool/app_debug.rs` past the 500-production-line budget (458 lines remain);
  the log-tool functions it sits beside (`ask_the_window`, the argument validators) are the next
  extraction a follow-up branch after the `#app-debug` stack lands can take.

## Scoped verification (touched packages only; whole-workspace health is CI's)

- `./test -p tddy-app-debug` — all targets pass (36 tests: the 2 `eval_calls` unit tests among
  them; the pump's, gate's, audit's and window-routing suites unchanged).
- `./dev cargo test -p tddy-daemon-rpc --test app_debug_eval_acceptance` — 3 pass / 0 fail (the
  three end-to-end acceptance tests through n1's gate and n2's pump);
  `--test app_debug_logs_acceptance` — 2 pass / 0 fail (n2's acceptance suite, whose fake page
  needed the two new eval request bodies to compile).
- `./dev cargo test -p tddy-coder --test web_server_frame_headers` — 1 pass / 0 fail;
  `--lib web_server` — 7 pass / 0 fail.
- `bun test src` (`tddy-client-web`) — 179 pass / 0 fail (the 5 `evalRunner` tests among them);
  `tsc --noEmit` clean.
- `bun test src` (`tddy-web`) — 196 pass / 0 fail, the wiring boundary included.
- `bun run cypress:component --spec cypress/component/AppDebugEvalApproval.cy.tsx`
  (`tddy-web`) — 6 pass / 0 fail.
- `cargo clippy -p tddy-app-debug -p tddy-daemon-rpc -p tddy-coder -- -D warnings` — clean;
  `cargo fmt` applied.
