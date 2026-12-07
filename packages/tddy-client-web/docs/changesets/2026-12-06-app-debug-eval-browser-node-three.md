# 2026-12-06 — n3 `eval-browser`: the page's eval runner and approval prompt

**Type:** Feature

The page side of an app debug eval (`#app-debug` n3, decision D2, threats T7 and T8):

- `appDebug/evalRunner.ts` — `createEvalRunner`: `approve` asks the operator (through `ask`, the
  approval modal) unless the window is framed, which denies at once, and refuses a second prompt
  while one waits; `expectRun` records a `RunApprovedEval` for an approved prompt; `runApproved` is
  the only way code runs — it refuses a request id that is not an approved, pending run, runs
  exactly once, settles the value as JSON or the error by its message (`TypeError: boom`), and
  answers an over-`EVAL_RESULT_CAP` (64 KiB) result as an error naming the cap.
  `runApprovedScript` compiles the approved script as an async function body the browser runs;
  Tddy Desktop's native evaluation (n5) calls `runApproved` with the function it compiled outside
  the page's CSP.
- `appDebug/AppDebugEvalApproval.tsx` — the approval prompt: the full script, the session and
  project asking, the principal, and a warning that the script runs with the operator's sign-in;
  **Deny** focused; no decision within `APP_DEBUG_EVAL_APPROVAL_TIMEOUT_MS` (60 s) is a denial;
  renders only in a top-level window.
- Both are exported through the new `tddy-client-web/appDebug` barrel (the export map gains
  `./appDebug`, and `./appDebug/*` stays file-per-module).

The component lives here rather than in `tddy-web`: that package is wiring only
(`wiringBoundary.test.ts`), and this is the feature's page-side code — the implementer's placement
at green, pending operator review of the PR.
