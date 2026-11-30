# 2026-11-30 — A remote call that waits for authentication fails at once, naming the URL

**Type:** Bug Fix

The start ledger folds a `needs_authentication` event into its record (`error_kind =
"needs_authentication"` plus `StartNeedsAuthenticationRecord` — host, kind, url when the prompt
named one, advice) when the start ends failed, and the `StartAttention` hook tells the operator
once per start that ended that way, after the outcome is persisted.
