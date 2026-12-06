# 2026-12-06 — The WatchSessions feed's contract: it never goes quiet

**Type:** Bug Fix

`docs/watch-sessions.md` now states what the feed guarantees after the quiet-stream fixes: the
stream ends only when the caller goes away, the daemon stops, or the feed can no longer vouch
for the list it pushed — in that last case with the error that says why (its listing task died,
or listing this host failed twice in a row); a watch opened mid-life nudges the feed and
snapshots a listing made after it attached; a lagged subscription's recovery snapshot is not
followed by stale events.
