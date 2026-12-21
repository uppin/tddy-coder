# 2026-12-20 — The passphrase notice kind travels the activity stream

**Type:** Feature

`streams.rs` carries the `PassphraseNotice.kind` on the wire, so a vault prompt's notice reads
as a vault prompt downstream. No behaviour change for key prompts.

Cross-package scope: [`2026-12-20-vault-prompt-unlock-gate.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-unlock-gate.md).
