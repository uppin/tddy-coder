# 2026-12-20 — The auth service shares the one unlock throttle

**Type:** Feature

`auth_service/vault/backoff.rs` is gone — moved with `UnlockThrottle` into `tddy-credentials` —
and the auth service holds the shared `Arc<UnlockThrottle>` (`with_unlock_throttle`), so
`UnlockVault` and the start's vault prompt count wrong passphrases against the same backoff. The
throttle's errors are its own (`Throttled { retry_after }`, `ThrottleStopped`), mapped to RPC
statuses at the three call sites. Behaviour otherwise unchanged.

Cross-package scope: [`2026-12-20-vault-prompt-unlock-gate.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-unlock-gate.md).
