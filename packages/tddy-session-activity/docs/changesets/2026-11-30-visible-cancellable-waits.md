# 2026-11-30 — Pending waits: a waits registry beside the stream leases

**Type:** Feature

`session_watches/waits.rs` records every held `WaitSessionWatchEvents` stream as a wait keyed by
its `stream_id`: owner, `WaitScope`, start, deadline. `register_wait` records or renews a call's
wait (a renewal keeps the start, moves the deadline) and stops, as `replaced`, any other pending
wait of the same owner holding one of the named watches. `pending_waits_of` and
`pending_waits_in_project` list what is pending, oldest first; `stop_own_wait` (agent) and
`cancel_wait` (operator, recording their OS user) end a wait with a cause and fire its
`watch_wait_stop` receiver, so the held call answers `stopped` at once; `wait_stop_cause` answers
how a wait ended — `timed_out` past its deadline — kept one lease grace for the stream's late
call. The registry is in memory only, like the leases. `StreamRefusal::Superseded` is replaced by
`Replaced { by_wait_id }` — takeover answers replace-with-notice, never a refusal.

The store's `waits` map is `WaitRegistry`, in memory; nothing persists.
