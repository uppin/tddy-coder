# 2026-12-20 — Add-key answers this daemon's prompts through its store

**Type:** Feature

`useOperatorPrompts.ts` follows the serving daemon's feed over its same-origin/IPC client and
`useOperatorPromptAnswer.ts` answers and declines; `HostAddKeyAction.tsx` and
`HostPassphraseDialog.tsx` use them for this daemon's prompts and close on resolution. A LAN
origin sees the prompt with the "answer from this machine" message instead of the field.

Cross-package scope: [`2026-12-20-vault-prompt-operator-prompt-store.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-operator-prompt-store.md).
