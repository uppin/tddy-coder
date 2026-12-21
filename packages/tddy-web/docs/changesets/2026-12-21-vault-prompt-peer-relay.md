# 2026-12-21 — Peers' prompts read from the operator store

**Type:** Feature

Peers' prompts come from `useOperatorPrompts` (no per-host feed); the clone-passphrase dialog
answers a peer's prompt through the store the serving daemon encrypts under. `docs/` carries the
State B transfer: [`insecure-origin-constraints.md`](../insecure-origin-constraints.md) (prompt
answers hold no keys — the local rule replaces the secure origin).

Cross-package scope: [`2026-12-21-vault-prompt-peer-relay.md`](../../../../docs/dev/changesets/2026-12-21-vault-prompt-peer-relay.md).
