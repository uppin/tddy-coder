# 2026-11-30 — A running remote call is visible, and a dead start stops it on the target

**Type:** Bug Fix

Cross-package entry: [docs/dev/changesets](../../../docs/dev/changesets/2026-11-30-remote-call-visibility-and-cleanup.md).

This package: the start ledger folds `remote_call_activity` into
`StartLedgerRecord.in_flight_remote_calls` (`InFlightRemoteCall`: `call_id`, `host`, `command`
cut to its head, `last_stderr` scrubbed and capped at 400 characters), clears a call when its own
`remote_call` arrives (an id of `0` clears nothing), bounds the list like `remote_calls`, and
advances `updated_at_unix_ms` on each.
