# 2026-12-20 — The prompt and UnlockVault share one backoff

**Type:** Feature

The auth entries build threads the shared `UnlockThrottle` through, and the shared-backoff
acceptance test (`vault_backoff_shared_acceptance`) proves wrong passphrases through the prompt
and through `UnlockVault` count against the same backoff. `auth.rs` stands at 576 production
lines (was 566); the split stays deferred.

Recorded in [`oversized-file-auth.md`](../code-issues/oversized-file-auth.md).

Cross-package scope: [`2026-12-20-vault-prompt-unlock-gate.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-unlock-gate.md).
