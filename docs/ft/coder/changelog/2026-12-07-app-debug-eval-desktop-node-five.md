# 2026-12-07 — App debug tools: approved scripts also run in the Tddy Desktop webview, awaited results included

Node n5 (`eval-desktop`) of the `#app-debug` streak: `AppDebugEval` now works in the Tddy Desktop
webview, and the release CSP stays `script-src 'self'` — the page still cannot compile code, which
is the point (D10, threat T7):

- **Where a script runs is the target's decision.** A browser tab runs its approved script in the
  page (n3); a desktop window runs it through the host's native webview evaluation, which the
  page's CSP does not govern. The daemon decides per call, before the operator is asked.
- **The native evaluation only starts the script.** After the operator clicks **Run**, the daemon
  sends the `RunApprovedEval` request (the page records the run), then starts the script through
  the webview's own evaluation: a wrapper calls the page's `window.__tddyAppDebug.runApproved`
  hook with the run's request id and the script as an async function — the same single-use,
  approved-run-only door every other run goes through. A synchronous throw (a missing hook, a
  syntax error) comes back as an error value, never lost, and the run id is embedded as a JSON
  string so a quote in it cannot close the call.
- **Awaited results come back identically on both targets.** The page answers the settled value
  over the same request path as a browser tab: awaited results included (D10).
- **A desktop window without a native evaluator refuses.** A daemon no host gave an evaluator to
  refuses a desktop window's eval before the operator is asked — an approval for a script that
  cannot run is a prompt clicked for nothing — and the page is never sent an in-page run its CSP
  would block.
- **Every call is gated and audited** as every other app debug tool's is; the approval phase —
  the modal, the 60 s deadline, one pending eval per window, deny as the default — is unchanged.
