# 2026-12-04 — NewSessionModal replaces OrchestratorComposer

**Type:** Feature

The project header's "+" opens **NewSessionModal** — a dialog with four session kinds (Coding,
Orchestrator, Main checkout, Shell), a kind picker that remembers the kind last started from it in
the browser, and the model roster that pairs each harness with its model family. Per-kind field
components, `modelRoster.ts`, `newSessionModalRequest.ts` (one request builder per kind, plus the
Shell tab and the More-options hand-off), `useNewSessionModalStart.ts` and `lastUsedKind.ts`;
`OrchestratorComposer` is removed, the Orchestrator kind keeping
`buildOrchestratorComposerRequest`. Four Cypress component specs and 31 unit tests pin the
contract.

Product: [Create-session package § New session modal](../../../../docs/ft/web/create-session-package.md#new-session-modal).
