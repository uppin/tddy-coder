# PRD — Forward timeouts reach the codebase-connection watcher

**Date**: 2026-12-19
**PRD Type**: Bug Fix
**Streak**: `#deaf-peer` 4/5 (standalone)

## Affected features

- [livekit-peer-discovery.md](../livekit-peer-discovery.md) — forward outcomes
- [remote-managed-worktree.md](../remote-managed-worktree.md) — a split session's codebase host shown disconnected

## Summary

A split session's codebase host is shown disconnected when a call to it goes unanswered — in
theory. In practice the common room's deadline drops the forward before the LiveKit forwarder can
report its outcome, so the watcher never records "unanswered" and a host that stopped answering
still shows as connected.

## Proposed changes

- When the common room's deadline expires on a forward (a unary call, or opening a stream), it tells
  the forwarder, which records the peer as **unanswered** with the timeout's text.
- The deadline stays where it is: one place, the common room.

## Acceptance criteria

- [ ] A unary forward the peer never answers is reported to the forwarder as elapsed
- [ ] A stream open the peer never answers is reported as elapsed
- [ ] An answered forward reports no elapsed deadline
- [ ] The LiveKit forwarder records an elapsed forward as unanswered at the codebase-connection watcher
