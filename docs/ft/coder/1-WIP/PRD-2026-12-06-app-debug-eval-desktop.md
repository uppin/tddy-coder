# App debug tools — n5: script evaluation in the Tddy Desktop webview — PRD

**Date**: 2026-12-06
**PRD Type**: Enhancement (slice of a new capability)
**Streak**: `#app-debug` — n5 of 5. The feature design of record (gate, threat model, capability
matrix, decisions D1–D10) is n1's PRD on `plan/app-debug-tools` (#1160).

## Affected Features

- **Primary**: [Tddy Desktop (Tauri)](../../desktop/tddy-desktop-tauri.md): the webview becomes an eval
  target, and the release CSP is unchanged.
- [Managed codebase subagents / session tools](../managed-codebase-subagents.md): `AppDebugEval` gains
  the desktop target.

## Summary

The approve-then-run eval from n3 also works in the Tddy Desktop window, on macOS and Linux, with
awaited results.

## Proposed Changes

- The approval modal is the same as in the browser (n3).
- On **Run**, the desktop app evaluates natively in its own webview, which the page's CSP does not
  govern. That evaluation only starts the approved script inside the page's debug agent, which answers
  the settled value. So scripts may `await`, just as in a browser tab.
- The release CSP (`script-src 'self'`, no `unsafe-eval`), the Tauri capability file and the IPC
  command set are unchanged. No devtools feature is enabled.
- Windows remains "not shipped" in the capability matrix.

## Acceptance Criteria

- [ ] With the release CSP, an approved eval in the desktop window returns its settled value,
      including from a script that `await`s.
- [ ] A rejected or thrown script comes back as an error.
- [ ] A desktop-target eval never runs without the operator's **Run** in that window.

## References

- n3 `eval-browser`: approval phase and `runApproved`. n1 `windows` (#1160): gate and audit.
