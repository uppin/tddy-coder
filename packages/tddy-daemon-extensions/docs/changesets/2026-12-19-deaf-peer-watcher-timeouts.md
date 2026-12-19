# 2026-12-19 — `PeerForwarder` grows an `on_deadline_elapsed` hook

**Type:** Fix

The caller's deadline drops a forward's future, so an unanswered peer is invisible to the
transport unless the deadline's owner says so. `PeerForwarder` gains
`on_deadline_elapsed(&self, peer_id: &str, status: &Status)` with a default no-op: the caller's
deadline expired on a call to that peer — a unary call, or opening a stream — and `status` is
the `DEADLINE_EXCEEDED` the caller got.

Port grows 76 → 84 production lines. No existing implementor changes behaviour. PR #1261.
