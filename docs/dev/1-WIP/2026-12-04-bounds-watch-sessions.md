# Changeset: the sessions drawer follows a pushed session list instead of polling it

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — proto contract change (new RPC + messages, committed TS regen, closed-world tripwire), daemon concurrency (one shared feed, per-peer pacing, diffing, fan-out), stream reconnect in the web; operator kept it one node
**Streak**: `#bounds` 7/14 — `feature/bounds/watch-sessions`

## Initial Discovery

[2026-12-04-bounds-watch-sessions-initial-discovery.md](./2026-12-04-bounds-watch-sessions-initial-discovery.md) — Exploration 3 § Gap 5 is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-10-23-session-status-streams-do-not-reconnect.md](../todo/2026-10-23-session-status-streams-do-not-reconnect.md) | **⚠ DURING.** The drawer's new stream must not repeat that defect: this node builds a reconnect-with-backoff helper in `tddy-session-web` for `WatchSessions`; the three hooks the entry names are not migrated here (entry stays open; at wrap note the helper exists). |
| `tddy-service/tests/unbundle_service_split.rs` `RESIDUAL_METHODS` | **⚠ DURING.** Closed list: add `WatchSessions` (array length 29 → 30) and to `SESSION_METHODS`. |
| [2026-11-29-cross-host-watch-follow-names-a-per-run-routing-id.md](../todo/2026-11-29-cross-host-watch-follow-names-a-per-run-routing-id.md) | **ℹ Reference** — peer addressing for the per-peer listing uses the same peer identity `peer_session_listing.rs` uses today. |

## Affected Packages

- **tddy-service**: `proto/session.proto` (RPC + messages), `tests/unbundle_service_split.rs`
- **tddy-agent-launch**: `src/session_list_feed.rs` (new), `src/peer_session_listing.rs` (paced shared listing)
- **tddy-session-lifecycle**: `SessionService` serves `WatchSessions`
- **tddy-session-web**: `src/sessionManager.ts`, `src/rpc/streamReconnect.ts` (new), `lib/sessionsRefreshBridge.ts`
- **tddy-client-web**, **tddy-rust-typescript-tests**: regenerated `session_pb.ts`

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-watch-sessions.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-watch-sessions.md)
- [docs/ft/coder/session-layout.md](../../ft/coder/session-layout.md)
- [docs/ft/daemon/agent-session-status.md](../../ft/daemon/agent-session-status.md)

## Summary

`SessionService.WatchSessions(WatchSessionsRequest{include_peers}) returns (stream SessionListEvent)`;
`SessionListEvent` is one of `snapshot` (all sessions), `upsert` (one session) or `removed` (a session id
and host). The daemon's single `SessionListFeed` re-lists on session notifications, sessions-directory
changes and a 30 s fallback, diffs, and broadcasts to every subscriber; peers come from one `PeerListing`
per peer (15 s, ×2 per unchanged round up to 60 s). The drawer's `SessionManager` follows the stream,
closes it while hidden, resubscribes when visible, reconnects with backoff after an error and clears the
error on the next event; `requestSessionsRefresh()` asks the feed to re-list now.

## Background

71k ListSessions in 51 h (2026-12-04); each scans every session dir on the shared blocking pool and fans out
to every peer. Operator (2026-12-04): new stream; the daemon watches peers once.

## Responsibility

- Proto: `WatchSessions`, `WatchSessionsRequest`, `SessionListEvent`, `SessionListSnapshot`, `SessionRemoved` (reusing the existing session message for upserts).
- `tddy_agent_launch::session_list_feed::{SessionListFeed, SessionListChange}` and `PeerListing` pacing.
- The `SessionService` handler.
- `SessionManager` stream following; `streamReconnect` helper.
- Tripwire entries; TS regeneration.

## Boundaries

- `ListSessions` stays as is (tools, create-session catalogs, one-shot callers).
- The three streams in TODO 2026-10-23 are not migrated.

## Placement

**Streak:** `#bounds` — n7 of 14
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it.

## Dependencies

None — standalone. Nothing in this PR is another node's surface.

## Draft PR contract

First push: the proto (with regenerated TS committed — a third commit if the regen gate needs it), the
handler returning `Unimplemented`, `SessionListFeed` / `PeerListing` with `// TODO(watch-sessions)` bodies,
the tripwire entries, `SessionManager`'s stream-following API, and the failing Rust and Cypress tests.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — Rust tests drive the feed with an in-memory session source and peer doubles; Cypress uses the in-memory RPC backend.
**Concurrent with:** n1, n2, n3, n4, n5, n6
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] Proto + regen + tripwire
- [ ] Feed (local) with diffing and fan-out
- [ ] Shared paced peer listings
- [ ] Handler
- [ ] Drawer follows the stream; reconnect helper; hidden-tab handling

## Technical Changes

### State A

- `session.proto:24-69` unary `ListSessions` only.
- `sessionManager.ts:37,55,111-124,213` 2 s `setInterval`, `includePeers: true`, no in-flight guard, no hidden pause.
- `peer_session_listing.rs:1-13,44-72` per-poll fan-out to every peer, 3 s deadline (`:25`).
- `session_coordinate_handlers.rs:50-104,443-492` listing cost.
- Change signals available: `SessionNotificationBus` (`tddy-session-activity/src/session_notifications.rs:74`), `notify` crate (used by `tddy-daemon-rpc/src/work_queue/queue_changes.rs`).

### State B

- One feed per daemon; N tabs cost one local listing per change and one listing per peer per pacing interval.

### Delta

- Files under Affected Packages; tests below.

## Implementation Milestones

- [ ] Proto + regen + tripwire
- [ ] Feed + tests
- [ ] Peer pacing + tests
- [ ] Handler + acceptance test
- [ ] Web + Cypress

## Testing Plan

Rust: feed acceptance tests with an injected session source and peer listing doubles under paused time;
one handler acceptance test through `SessionService`. Web: Cypress component test of the drawer with
`mountWithRpc` + `anInMemoryRpcBackend` streaming events and failing once; bun unit test of the reconnect
helper.

## Acceptance Tests

**tddy-agent-launch** — `packages/tddy-agent-launch/tests/session_list_feed_acceptance.rs`
- `a_watcher_receives_a_snapshot_then_an_upsert_when_a_session_starts`
- `a_deleted_session_is_pushed_as_a_removal`
- `two_watchers_cause_one_listing_of_each_peer_per_interval`
- `an_unchanged_peer_is_listed_less_often_up_to_sixty_seconds`

**tddy-session-lifecycle** — `packages/tddy-session-lifecycle/tests/watch_sessions_acceptance.rs`
- `watch_sessions_streams_the_daemons_sessions_with_peers_merged`

**tddy-service** — `packages/tddy-service/tests/unbundle_service_split.rs`
- (existing) `connection_service_ends_at_exactly_the_residual` passes with `WatchSessions` listed

**tddy-session-web** — `packages/tddy-session-web/cypress/component/SessionsDrawerWatchAcceptance.cy.tsx`
- `the drawer shows a session pushed by the stream without polling`
- `the drawer makes no ListSessions call while its stream is open`
- `the drawer shows a stream failure, reconnects and clears the error on the next event`
- `a hidden tab closes its stream and gets a fresh snapshot when visible again`

## Technical Debt & Production Readiness

_(populated during development)_

## Refactoring Needed

### From /validate-changes

_(none yet)_

### From /validate-tests

_(none yet)_

### From /validate-prod-ready

_(none yet)_

### From /analyze-clean-code

_(none yet)_

## Validation Results

### /validate-changes

_(not run)_

### /validate-tests

_(not run)_

### /validate-prod-ready

_(not run)_

### /analyze-clean-code

_(not run)_

## Decisions & Trade-offs

- **One node at complexity 5** (operator kept it one node, 2026-12-04): splitting the daemon RPC from the drawer would ship an unused endpoint or a half-migrated drawer.
- **Peers paced 15 s → 60 s** while unchanged; a peer's own session changes are not pushed across hosts in this node (that would need a forwarded stream per peer — the rejected option).

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-watch-sessions-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-service`, `./test -p tddy-agent-launch`, `./test -p tddy-session-lifecycle`, `./test -p tddy-session-web`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-service -- -D warnings`, `cargo clippy -p tddy-agent-launch -- -D warnings`, `cargo clippy -p tddy-session-lifecycle -- -D warnings`, `cargo fmt --all --check`, the web package's lint)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
