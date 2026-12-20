# The session list carries peers' starts too - PRD

**Date**: 2026-12-20
**PRD Type**: Enhancement
**Streak**: `#start-tab` — n6 of 8 (branch `feature/start-tab/peer-starts`)

## Affected Features

- **Primary**: `packages/tddy-service/docs/watch-sessions.md` — with `include_peers` and
  `include_starts`, the list carries every connected daemon's starts as it carries their sessions.
- **Related**: [session-drawer.md](../../web/session-drawer.md) § Cross-Host Active Sessions.

## Summary

`ListSessions` and `WatchSessions` asked with both `include_peers` and `include_starts` answer the
caller's starts on every connected daemon, not only this one: a peer is asked for its own starts in
the same listing that already asks it for its sessions, and the feed diffs and broadcasts peers'
starts like peers' sessions (`start_upsert`, `start_removed`), at the feed's peer pacing. A start on
an unreachable peer is not listed; the peer is named unreachable as today.

## Background

n3 lists this host's starts. The operator's starts run on other daemons too (mantas-udoo-ros, Coder
and SSH targets behind a peer). A start the browser made itself already shows at once (n7/n8's
optimistic row) and its tab reads the peer directly (n5), but a start made elsewhere — by an
orchestrator on a peer, or before a reload — is listed only through the peer fan-out.

## Proposed Changes

### What's Changing

1. Peer listing asks each peer with `include_starts` when the caller asked for it, and returns the
   peer's own starts (`daemon_instance_id` = that peer) beside its sessions.
2. The feed stores each peer's starts with its sessions and diffs them per peer, broadcasting
   `start_upsert` / `start_removed`; a peer that becomes unreachable has its starts removed with its
   sessions' handling (as the unreachable event already describes).
3. A peer whose answer holds a running start is paced at the 15 s floor (not doubled), so a peer's
   running start's latest line is at most ~15 s old in the list.

### What's Staying the Same

- Dismiss and the Progress tab address the owning host directly (n4, n5) — nothing is forwarded.
- Peers' sessions, pacing for peers without running starts, unreachable handling.

## Impact Analysis

### Technical Impact

`tddy-agent-launch` (`session_list_feed_ports.rs` `ProductionPeerLister`, `session_list_feed_task.rs`
peer diffing, `PeerSessionListing`), tests in `tddy-daemon-rpc` with the in-process two-host harness
(`InProcessPeers`) — no LiveKit.

### User Impact

Starts on every connected host are in the list, for every viewer.

## Implementation Plan

See `docs/dev/1-WIP/2026-12-20-start-tab-peer-starts.md`.

## Acceptance Criteria

- [ ] A start running on host B appears in host A's `ListSessions{include_peers, include_starts}`
  with `daemon_instance_id = B`.
- [ ] A watcher on host A gets B's start as `start_upsert`, its newer latest line within the peer
  pacing floor, and `start_removed` once B lists its session.
- [ ] Without `include_starts`, peers are asked exactly as before.
- [ ] An unreachable peer's starts are not listed and the peer is named unreachable.
- [ ] Only the caller's own starts on a peer are listed: the peer is asked with the caller's identity
  and lists that user's starts, never another OS user's (decided at the 6e review, 2026-12-20).

## References

- Streak `#start-tab`: depends on n3 (list-starts).
