# 2026-12-20 — The start-form dialog answers through the prompt store

**Type:** Feature

`HostStartPassphrasePrompt.tsx` answers this daemon's prompts through its prompt store, with no
Web Crypto, and closes when the prompt resolves elsewhere. A cancel declines.

Cross-package scope: [`2026-12-20-vault-prompt-operator-prompt-store.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-operator-prompt-store.md).
