# 2026-12-21 — OperatorPromptKey and the store double's peer surface

**Type:** Feature

New `operatorPromptKey.ts`: `operatorPromptKeyOf` is the single place the wire fingerprint and
standing are read — views carry the pair as `OperatorPromptKey` and never compute with it. The
store double carries `hostKeyFingerprint`/`standing` on a raised prompt, `answerBytes` on a
received answer (a desktop credential is a protobuf, not text), and `confirmPeerHostKey` with
`confirmations()`.

Cross-package scope: [`2026-12-21-vault-prompt-peer-relay.md`](../../../../docs/dev/changesets/2026-12-21-vault-prompt-peer-relay.md).
