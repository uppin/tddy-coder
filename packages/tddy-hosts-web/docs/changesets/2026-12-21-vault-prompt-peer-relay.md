# 2026-12-21 — Dialogs answer through the store; browser crypto removed

**Type:** Feature

`encryptForHost`, `hostKeyFingerprint`, `hostKeyPinning`, `subtleCrypto` and `useHostPromptAnswer`
are deleted with their tests; every dialog (add-key, desktop sign-in, overlay, passphrase) answers
through `useOperatorPromptAnswer`, and a changed peer key is confirmed through
`confirmPeerHostKey` (`operator-prompt-key-changed`, `operator-prompt-confirm-key` test ids).
`noBrowserCrypto.test.ts` scans the prompt-answering packages for any Web Crypto call, and asserts
the five modules are gone.

Cross-package scope: [`2026-12-21-vault-prompt-peer-relay.md`](../../../../docs/dev/changesets/2026-12-21-vault-prompt-peer-relay.md).
