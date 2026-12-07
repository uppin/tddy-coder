# 2026-12-06 — App debug tools: a granted session runs a script in a browser tab once the operator approves it there

Node n3 (`eval-browser`) of the `#app-debug` streak: over n2's daemon→page request path, the new
`AppDebugEval` tool evaluates a script in the operator's browser tab — but only after the operator
clicks **Run** in that tab (D2, threat T7):

- **The approval prompt** shows the full script, the session (name and id) and project asking, the
  requesting principal, and a warning that the script runs with the operator's sign-in. **Deny** is
  focused, so Enter cannot run the script by accident. No decision in 60 s is a denial, a second
  eval is refused while one waits, and a framed window denies at once without showing anything.
- **The approved script** runs as an async function body, so it may `await`; the settled value
  comes back as JSON (capped at 64 KiB rather than truncated), and a thrown or rejected error comes
  back as the tool's error message. The deadline is 10 s after Run.
- **The page runs only what it approved**: the runner accepts a run request only under an approval
  the operator granted in this window, exactly once — a replayed or unapproved run id is an error
  with no code running.
- **The audit** records the full script and its SHA-256 with the `requested` record, and the
  approval decision (`denied`, or `completed` / `failed` for the script's own outcome) with the
  same `audit_id`.
- **The served dashboard forbids framing**: every response carries
  `Content-Security-Policy: frame-ancestors 'none'` and `X-Frame-Options: DENY`, so a hostile page
  cannot clickjack the Run button (threat T8).

The approval phase travels as two single-use requests on n2's path (`ApproveEval` →
`EvalApproval`, then `RunApprovedEval` → `EvalResult`), so a request is answered once and the run
is bound to the one approval that carried it. The Tddy Desktop webview is n5's target and its CSP
is unchanged.
