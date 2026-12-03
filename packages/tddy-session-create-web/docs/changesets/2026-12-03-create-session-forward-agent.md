# 2026-12-03 — "Forward my SSH agent" on the New-session form, and a refusal shown as the daemon wrote it

**Type:** Feature

Node 2 of `#target-key` (PR #1103) — the form's side of the target key check (#1102). See the
cross-package entry
[`docs/dev/changesets/2026-12-03-target-key-forward-checkbox.md`](../../../dev/changesets/2026-12-03-target-key-forward-checkbox.md)
and [`docs/ft/web/create-session-package.md`](../../../ft/web/create-session-package.md).

- New `src/CreateSessionForwardAgentToggle.tsx`: the checkbox and its while-ticked warning, plus
  `useForwardSshAgentToggle(sessionTarget)` — `null` without a target, the choice cleared whenever
  the target changes (by value).
- `useCreateSessionPaneState` feeds the hook from `sessionTarget` and puts `forwardSshAgent` in the
  form; `CreateSessionPane` renders the toggle under the host field when the start is neither a
  project-home nor an orchestrator start.
- `createSessionRequest.ts`: `CreateSessionFormValues.forwardSshAgent`;
  `buildStartSessionRequest` sends `forwardSshAgent: true` only together with `target`.
- `useCreateSessionSubmit` reports a refused start through `rpcFailureText`;
  `CreateSessionActions` renders it with `role="alert"` and `whitespace-pre-line`.
- Specs: `CreateSessionForwardAgentAcceptance.cy.tsx` (7 scenarios over an in-memory RPC backend),
  the builder case `sends forwardSshAgent only together with a target`, and the parity spec's
  derived-host-with-forwarding placement.
