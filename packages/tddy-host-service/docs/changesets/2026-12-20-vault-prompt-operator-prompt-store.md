# 2026-12-20 — Registry plaintext answers, declines, and the operator prompt store

**Type:** Feature

`host_prompts/reply.rs` carries `PromptReply` (`Encrypted` / `Plaintext` / `Declined`) through
the three consumers (askpass endpoint, add-key host message, desktop sign-in handoff). The
`HostPromptRegistry` answers in plaintext, declines, and emits a `PromptEvent` feed of issued
plus resolved prompts (`PromptResolution` gains `Declined`). `operator_prompt_store.rs` is the
`OperatorPromptService` impl: operator-only throughout, `require_this_machine` on answer and
decline, daemon-id filter (another daemon's prompt is `Unimplemented` until n4).

`host_prompts.rs` stands at 565 production lines (was 441); not split here — n3, n4 and n5 all
touch it. Recorded in [`oversized-file-host-prompts.md`](../code-issues/oversized-file-host-prompts.md).

Cross-package scope: [`2026-12-20-vault-prompt-operator-prompt-store.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-operator-prompt-store.md).
