# 2026-12-20 — `operator_prompts.proto`: the serving daemon's prompt store service

**Type:** Feature

New `proto/operator_prompts.proto`: `OperatorPromptService` with `StreamOperatorPrompts`
(primed with the caller's outstanding prompts, then issued plus resolved updates),
`AnswerOperatorPrompt` (plaintext, single use) and `DeclineOperatorPrompt`. The answer request
prints redacted (`operator_prompts_redacted_debug.rs`, covered by test). Generated in its own
scratch directory (prost writes a module per imported package).

Cross-package scope: [`2026-12-20-vault-prompt-operator-prompt-store.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-operator-prompt-store.md).
