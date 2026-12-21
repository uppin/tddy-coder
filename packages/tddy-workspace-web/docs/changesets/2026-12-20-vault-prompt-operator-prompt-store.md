# 2026-12-20 — `isThisMachineOrigin` re-exported from its new home

**Type:** Feature

The origin check moved down to `tddy-client-web` (which `tddy-hosts-web` can depend on);
`signin/thisMachineOrigin.ts` re-exports it, so existing imports keep working.

Cross-package scope: [`2026-12-20-vault-prompt-operator-prompt-store.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-operator-prompt-store.md).
