# The sessions drawer follows a pushed session list instead of polling it - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#bounds` 6/13 (`feature/bounds/watch-sessions`)

## Affected Features

- [docs/ft/coder/session-layout.md](../../coder/session-layout.md) — the sessions drawer's list source
- [docs/ft/daemon/agent-session-status.md](../agent-session-status.md) — status changes reach the list by push
- [docs/ft/web/app-shell.md](../../web/app-shell.md) — the default route's drawer

## Summary

A new server-push RPC, `SessionService.WatchSessions`, streams the session list: a snapshot first, then
an upsert for each session that appears or changes and a removal for each that goes. The daemon keeps
**one** shared list feed — re-listed when a session notification arrives, when the sessions directory
changes, and on a slow fallback — and fans it out to every subscriber, so the cost no longer scales with
open tabs. Peer daemons' sessions come from **one shared, paced listing per peer** (15 s, backing off to
60 s while unchanged) merged into the same stream. The drawer subscribes instead of polling
`ListSessions` every 2 s, pauses while the tab is hidden, and reconnects with backoff after a failure,
clearing the error on the first event. A host too old to serve the stream is shown as
needing an upgrade, naming it — the drawer does not fall back to polling.

## Background

71k `ListSessions` calls in 51 h of the 2026-12-04 Desktop log (≈ one tab at 0.5/s); each call scans every
session directory on the blocking pool QueryBranch also uses, and re-issues `ListSessions` to every peer
daemon. Operator decisions 2026-12-04: a new `WatchSessions` stream; the daemon watches peers once.

## Proposed Changes

### What's Changing

- `session.proto`: `WatchSessions(WatchSessionsRequest) returns (stream SessionListEvent)` and its messages.
- `tddy-agent-launch`: the shared `SessionListFeed` (local + peer listings, diffing, fan-out).
- `tddy-session-lifecycle`: the RPC served by `SessionService`.
- `tddy-session-web`: `SessionManager` follows the stream; `requestSessionsRefresh()` re-syncs the feed.
- Committed TS regeneration; the closed-world RPC tripwire learns the new method.

### What's Staying the Same

- `ListSessions` (still used by one-shot callers and tools); session content and ordering in the drawer.

## Impact Analysis

### Technical Impact

Proto contract change, daemon concurrency (shared feed, per-peer pacing), web. Largest node of the streak.

### User Impact

The drawer updates as soon as a session changes instead of on the next 2 s poll; hidden tabs cost nothing.

## Implementation Plan

One PR: proto + regen, feed, RPC, web manager, tripwire.

## Acceptance Criteria

- [ ] A watcher receives a snapshot, then an upsert when a session starts and a removal when one is deleted, without any poll.
- [ ] Two watchers on one daemon cause one listing of each peer per pacing interval, not two.
- [ ] A peer whose listing has not changed for several rounds is listed less often (up to 60 s).
- [ ] The drawer makes no `ListSessions` call while its stream is open and the tab is visible.
- [ ] The drawer shows the stream's failure, reconnects with backoff, and clears the error on the next event.
- [ ] A hidden tab closes its stream and resubscribes (fresh snapshot) when visible again.
- [ ] A host that does not serve `WatchSessions` is shown as needing an upgrade, named, with no sessions listed — the drawer does not fall back to polling.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-watch-sessions.md` (changeset)
