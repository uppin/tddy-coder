# App debug tools — n3: script evaluation in a browser tab, approved per call — PRD

**Date**: 2026-12-06
**PRD Type**: Enhancement (slice of a new capability)
**Streak**: `#app-debug` — n3 of 5. The feature design of record (gate, threat model, capability
matrix, decisions D1–D10) is n1's PRD on `plan/app-debug-tools` (#1160).

## Affected Features

- **Primary**: [Managed codebase subagents / session tools](../managed-codebase-subagents.md): `AppDebugEval`.
- [Local web dev](../../web/local-web-dev.md) / the served dashboard: frame-blocking headers.

## Summary

A granted session's agent can evaluate a script in the operator's browser tab. Each script runs only
after the operator clicks **Run** in that tab, and its awaited result comes back.

## Proposed Changes

- **The approval modal** in the target tab shows:
  - the full script;
  - the session name and id, the project, and the requesting principal;
  - a warning that the script runs with the operator's sign-in.

  The buttons are **Run** and **Deny**, and **Deny** is focused.
- **Approval rules.**
  - No answer within 60 s means denied.
  - Only one eval may wait per window, and a second is refused.
  - The modal renders only in a top-level window; a framed dashboard auto-denies.
- **Execution.** The approved script runs as an async function body, so it may `await`. The settled
  value is returned as JSON (capped at 64 KiB). A thrown or rejected error is returned as an error.
  The deadline is 10 s after Run.
- **Audit.** The record holds the full script, its SHA-256, the approval decision and its time.
- **Served page.** The dashboard the daemon serves gains `Content-Security-Policy: frame-ancestors
  'none'` and `X-Frame-Options: DENY`.

### What's staying the same

The desktop webview is not a target of this slice (n5). Nothing about the gate changes.

## Acceptance Criteria

- [ ] `AppDebugEval` runs only after **Run** in the target tab. **Deny** and a 60 s timeout are refusals.
- [ ] A script that `await`s returns its settled value, and a rejection comes back as an error.
- [ ] A framed dashboard auto-denies, and the served dashboard forbids framing.
- [ ] A second eval is refused while one waits for approval.
- [ ] Every eval is audited with its full script, its hash and the approval decision.

## References

- n1 `windows` (#1160): gate and audit. n2 `logs`: the request path.
