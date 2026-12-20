# 2026-12-20 — Desktop sign-in absorbs `PromptReply`

**Type:** Feature

`host_desktop_sign_in.rs` matches the registry's `PromptReply`: `Plaintext` carries the encoded
`DesktopCredentialAnswer` with no decryption round-trip. The dialog itself does not move onto
the store (n4).

`screen_sharing_service_tests.rs` stands at 1397 production lines (was 1373); not split here —
n3, n4 and n5 all touch it. Recorded in
[`oversized-file-screen-sharing-service-tests.md`](../code-issues/oversized-file-screen-sharing-service-tests.md).

Cross-package scope: [`2026-12-20-vault-prompt-operator-prompt-store.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-operator-prompt-store.md).
