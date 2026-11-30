# 2026-11-30 — A remote call that waits for authentication fails at once, naming the URL

**Type:** Bug Fix

`StartSessionEvent` gained `needs_authentication` (field 10,
`StartNeedsAuthentication { host, kind, url, advice }`), sent right before a start fails
`FAILED_PRECONDITION` because a command it ran on its target stopped to ask for a credential nobody
will answer, and `StartRemoteCall.Outcome` gained `OUTCOME_NEEDS_AUTHENTICATION`.
