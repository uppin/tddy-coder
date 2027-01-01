# 2027-01-02 — A target feed's lag the follower cannot see is logged, not published as a hook relay notification

**Category:** Deferred from `#queue-truth` 5/12
**Source:** `target-sync` changeset (PR #1701)

`target-sync` measures the hook log against the bytes the follower has delivered, and shows a stall on the
item as `session.events`. `fix/remote-session-events-relay` (PR #1710) publishes the follower's own states
(stalled, unreachable, resumed, not followed) as a `hook_relay` session notification that reaches the
operator. The lag `target-sync` sees — a stream that stays open and delivers nothing — is a stall that
follower cannot see, and today it reaches the operator only as a log line (`LoggedFeedAnnouncer`) and as the
item's danger signal.

**Why deferred:** `hook_relay` is not in this stack's base until #1710 merges; a second notification source
here would duplicate it.

**What would close it:** once #1710 is on `master`, replace `LoggedFeedAnnouncer` with an announcer that
publishes the stall and its end as `hook_relay` notifications of the target session.
