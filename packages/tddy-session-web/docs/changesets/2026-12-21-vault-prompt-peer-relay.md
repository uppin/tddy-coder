# 2026-12-21 — Pending passphrase items read peers from the store

**Type:** Feature

The pending-passphrase item answers through the operator prompt store, so a peer's passphrase
prompt is answered the same way as a local one — plaintext over the local link, encrypted by the
serving daemon under the peer's pinned key.

Cross-package scope: [`2026-12-21-vault-prompt-peer-relay.md`](../../../../docs/dev/changesets/2026-12-21-vault-prompt-peer-relay.md).
