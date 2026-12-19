# 2026-12-19 — `route_bidi_continuation` holds the sessions lock across a send

**Category:** Technical debt
**Source:** `2026-12-19-deaf-peer-serve-loop` (#1258)

`ServerEngine::route_bidi_continuation` (`packages/tddy-rpc/src/server_engine.rs`) holds the
`active_bidi_sessions` lock across `input_tx.send().await`. A bidi handler that stops draining its
full (64) input channel holds that lock, and `detach_peer` and `open_bidi_session` then wait on it —
a second path by which a serve loop can stall, outside what #1258's watchdog and detach-on-the-loop
remove (the watchdog reports it, nothing bounds it).

**Why deferred:** #1258 bounds the teardown of forwards; routing continuations is a separate
change to the engine's locking, outside its Boundaries.

**What would close it:** clone the session's `input_tx` under the lock, release it, then send (or
`try_send` with a refusal on a full channel), with a test where a handler stops draining and
`detach_peer` still returns.
