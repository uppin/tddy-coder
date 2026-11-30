# 2026-11-30 — A remote call that waits for authentication fails at once, naming the URL

**Type:** Bug Fix

A remote cut whose clone or fetch stops on a credential prompt fails `FAILED_PRECONDITION` through
`remote_checkout_failed`, after telling the start's stream `needs_authentication` — the url is
where to authenticate and `advice` what the operator does — while every other failure stays
`INTERNAL` with the target's words, scrubbed of credentials. `ProgressCalls::report` maps an ended
call that stopped on a prompt to `Outcome::NeedsAuthentication`.
