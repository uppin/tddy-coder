# 2026-12-06 — n5 `eval-desktop` has no end-to-end test through the daemon to the native evaluator

**Category:** Test gap (e2e)
**Source:** `#app-debug` n5 (`eval-desktop`, PR #1164), its changeset § Technical Debt

The wdio e2e (`packages/tddy-desktop/e2e/appDebugEval.e2e.ts`) covers the premise and the page hook
only: the release CSP blocks in-page evaluation, and `window.__tddyAppDebug` settles an awaiting
function. The full path — a signed-in operator, a granted session, an agent's `AppDebugEval`, the
Run click in the real webview, and the settled value reaching the tool result — is untested. The
daemon-side routing is covered by unit tests
(`packages/tddy-app-debug/tests/eval_routing.rs`: the native evaluator starts the approved script
under the run's request id and the page's answer over the pump is returned; a desktop window
without an evaluator is refused before the operator is asked), and the wrapper by unit tests in
`app_debug_evaluator.rs` — but nothing drives a real webview through the daemon.

**Why deferred:** the e2e harness cannot sign in — `packages/tddy-desktop/e2e/fixtures/` has no
fixture that completes GitHub sign-in (`signIn.e2e.ts` reaches only the start of it), so an
authenticated, granted session cannot be reached from a wdio test today.

**What closing it takes:** a sign-in-capable e2e fixture (or a test-mode identity the desktop
accepts), then extending `appDebugEval.e2e.ts` with the full daemon path under the release CSP.
