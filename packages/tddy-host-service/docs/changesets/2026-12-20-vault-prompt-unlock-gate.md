# 2026-12-20 — The vault prompt kind and the kind-agnostic prompt context

**Type:** Feature

`PromptKind::VaultPassphrase` travels the registry, the askpass endpoint
(`askpass/vault_passphrase.rs`: answer bytes as UTF-8 into a zeroed `SecretString`) and the wire
mapping; `PendingPrompt.context` generalises from the key type to `PromptAbout`
(`host_prompts/about.rs`: `PromptOperation::{Key, Vault}`). `operator_prompt_store.rs` stops
double-delivering a prompt the prime/follow gap would otherwise emit twice — required by this
PR's own one-prompt acceptance test, no API change.

`host_prompts.rs` stands at 571 production lines (was 565); not split here — n4 extends this
file. Recorded in [`oversized-file-host-prompts.md`](../code-issues/oversized-file-host-prompts.md).

Cross-package scope: [`2026-12-20-vault-prompt-unlock-gate.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-unlock-gate.md).
