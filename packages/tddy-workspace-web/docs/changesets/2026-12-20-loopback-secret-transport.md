# 2026-12-20 — Vault prompt names where to type off this machine

**Type:** Feature

`CredentialVaultPrompt` takes an injectable origin (default `window.location.origin`) and, off the
daemon's machine, shows where the passphrase is accepted instead of a field the daemon would
refuse. New `isThisMachineOrigin` (`localhost`, `*.localhost`, `127.0.0.0/8`, `[::1]`), with unit
and Cypress component coverage.

Cross-package scope: [`2026-12-20-vault-prompt-loopback-secret-transport.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-loopback-secret-transport.md).
