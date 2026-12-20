# Changeset: the session list carries peers' starts too (#start-tab 6/8)

**Date**: 2026-12-20
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — cross-daemon listing over the peer forward, feed diffing per peer, pacing change; integration tests with two in-process daemons
**Snapshot mode:** full — Rust

## Initial Discovery

[2026-12-20-start-tab-peer-starts-initial-discovery.md](./2026-12-20-start-tab-peer-starts-initial-discovery.md)

## Prerequisites

| Item | Verdict | What this change does |
|---|---|---|
| [`2026-12-06-session-list-feed-over-the-file-length-budget.md`](../todo/2026-12-06-session-list-feed-over-the-file-length-budget.md) | ⚠ DURING | Peer start state and diffing go in `session_list_starts.rs` (n3's module) and `session_list_feed_task.rs`; `session_list_feed.rs` gains no more than the peer-starts map. |
| [`2026-10-24-peer-forwarding-tests-use-livekit-below-the-binary-boundary.md`](../todo/2026-10-24-peer-forwarding-tests-use-livekit-below-the-binary-boundary.md) | ℹ Answered for this node | Tests use the `InProcessPeers` harness in `tddy-daemon-rpc/tests/support` — no LiveKit. The entry itself is not closed here. |

## Affected Packages

- **tddy-agent-launch**: `session_list_feed.rs` (`PeerSessionLister::list_peer` answer type), `session_list_feed_ports.rs` (`ProductionPeerLister`), `session_list_feed_task.rs` (peer starts diff, pacing), `peer_session_listing.rs` (`PeerSessions.starts`), `session_coordinate_handlers.rs` (`list_sessions_at_session_coordinate` merges peers' starts).
- **tddy-daemon-rpc**: new acceptance test.

## Related Feature Documentation

- [PRD-2026-12-20-start-peer-starts.md](../../ft/daemon/1-WIP/PRD-2026-12-20-start-peer-starts.md)
- `packages/tddy-service/docs/watch-sessions.md`

## Summary

A peer asked by the feed or by `ListSessions{include_peers, include_starts}` is asked with
`include_starts`, and its starts are merged and diffed per peer like its sessions; a peer answering a
running start is paced at the floor.

## Responsibility

- `PeerSessionLister::list_peer(&self, peer, include_starts: bool) -> Result<PeerListing, String>` with `pub struct PeerListing { pub sessions: Vec<SessionEntry>, pub starts: Vec<SessionStartEntry> }`.
- `PeerSessions.starts` in `peer_session_listing.rs`; `listed_with` merges them.
- Feed: per-peer starts state, `start_upsert` / `start_removed` for peers, removal of a peer's starts when it becomes unreachable, pacing floor while a peer holds a running start.

## Boundaries

- No proto change (n3 defined everything).
- No web change — the web already renders any host's start (n4) and reads it on its host (n5).
- No forwarding of `DismissSessionStart` or `WatchTask`.

## Placement

**Streak:** `#start-tab` — n6 of 8
**Unit:** stack `task-log` — position 5 of 7 (n1 · n3 · n4 · n5 · **n6** · n7 · n8)
**Base:** `feature/start-tab/progress-tab` (n5, #1279)
**Snapshot mode:** full
**Why stacked:** its tests need n3's start listing on the peer (behaviour). It sits above n4 and n5 only
because `gh stack` is linear — it does not depend on them (flattening cost: it waits for their merges).
(pass 2 reorder (2026-12-20, orchestrator for the operator): the modal hand-off's navigation test needs n5's start route green (n5 ⇒ modal-handoff), so the hand-off nodes moved to wave 4 and peer-starts (wave 3) moved below them, so the stack's waves don't step back. Labels: peer-starts n8→n6, modal-handoff n6→n7, pane-handoff n7→n8.)

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n3` list-starts | `include_starts` on `ListSessions`, `RegistryStartLister`, `StartLister`, feed start state and diffing for the own host, `starts_still_becoming_sessions` | asks each peer with `include_starts`; reuses the diff for peers | change the proto, the own-host listing, or dismiss |
| `n1` task-log | kept, labelled start tasks | the peer's starts in tests are real streamed starts on host B | — |

## Draft PR contract

`PeerListing`, the new `list_peer` signature (production lister ignores `include_starts` and returns
no starts, `// TODO(peer-starts): implement`), every existing `PeerSessionLister` double updated to
the new signature, and the failing tests below.

## Green wave

**Wave:** 3 of 5
**Greenable independently:** no — its acceptance tests list a real start on host B through n3's `ListSessions{include_starts}` (behaviour of n3, which needs n1).
**Concurrent with:** n5 (#1279)
**Blocks:** nothing by behaviour; n7 (#1280) and n8 (#1281) sit above it in the line only because the stack is linear

    n1 ⇒ n3      n1 → n5      n3 → n4 ⇒ n5 ⇒ n7 ⇒ n8      n4 ⇒ n7, n8      n5 ⇒ n8      n3 ⇒ n6      (n2: standalone)

    stack line and waves (pass 2, final): n1 1 · n3 2 · n4 2 · n5 3 · n6 peer-starts 3 · n7 modal-handoff 4 · n8 pane-handoff 5

## Scope

- [ ] Peers asked for starts when the caller asked for both
- [ ] Feed diffs peers' starts; unreachable peer's starts removed
- [ ] Pacing floor while a peer holds a running start
- [ ] Docs at wrap (`watch-sessions.md`)

## Technical Changes

### State A

- `PeerSessionLister::{peers, list_peer(peer) -> Result<Vec<SessionEntry>, String>}` (`session_list_feed.rs:33-40`); `ProductionPeerLister::list_peer` sends `ListSessionsRequest { session_token, include_peers: false }` (`session_list_feed_ports.rs:83-100`).
- `PeerSessionListing` / `PeerSessions { sessions, unreachable_hosts }` (`peer_session_listing.rs:31-40`).
- Peer pacing 15 s → doubling to 60 s when unchanged (`FeedPacing`).

### Delta

As Responsibility.

## Implementation — numbered green steps

1. **Signature.** `PeerListing` + new `list_peer`; update `ProductionPeerLister`, `PeerSessionListing`, and the doubles in `tests/session_list_feed_acceptance.rs`.
   Prove: `./dev cargo check -p tddy-agent-launch --all-targets`.
2. **Feed.** Per-peer starts map; diff with n3's start diff; unreachable → `start_removed` for its starts; floor pacing while any of a peer's starts is `RUNNING`.
   Prove: `./dev cargo test -p tddy-agent-launch --test session_list_feed_acceptance`.
3. **Production lister + ListSessions.** Send `include_starts`; merge peers' starts into `ListSessionsResponse.starts`.
   Prove: `./dev cargo test -p tddy-daemon-rpc --test peer_session_starts_acceptance`.
4. **Scoped gates.** `./dev cargo clippy -p tddy-agent-launch -p tddy-daemon-rpc -- -D warnings`; `./dev cargo fmt --all --check`; step 2/3 commands plus `./dev cargo test -p tddy-daemon-rpc --test cross_host_watch_acceptance`; push; CI.
5. **Docs** at wrap.

## Testing Plan

- **Acceptance** — `packages/tddy-daemon-rpc/tests/peer_session_starts_acceptance.rs` using `support::{InProcessPeers, Host, a_host, a_project, a_repo_with_origin, HOST_A, HOST_B}`: a streamed start on host B held mid-way (a slow worktree cut, as `start_cancel_acceptance.rs` does), listed from host A; `cut_link` for the unreachable case.
- **Feed** — new tests in `packages/tddy-agent-launch/tests/session_list_feed_acceptance.rs` with a peer double answering starts, paced by the test's `FeedPacing` (no sleeps; the existing tests advance a paused tokio clock — follow them).

## Acceptance Tests

### tddy-daemon-rpc — `tests/peer_session_starts_acceptance.rs`
- `a_start_running_on_another_host_is_listed_with_that_host`
- `a_peers_start_is_not_asked_for_without_include_starts`
- `a_peers_start_is_not_listed_while_the_peer_is_unreachable_and_the_peer_is_named`
- `another_users_start_on_a_peer_is_not_listed` — added at the 6e review: the peer is asked with the
  operator's identity and filters by it, as n3 does locally. Its host-b is built by
  `support::a_host_serving_another_user`, which maps a second user (`ANOTHER_USERS_TOKEN` → `someone-else`).

### tddy-agent-launch — `tests/session_list_feed_acceptance.rs` (new tests)
- `a_peers_start_reaches_a_watcher_as_an_upsert_naming_the_peer`
- `a_peers_start_is_removed_once_the_peer_lists_its_session`
- `a_peer_holding_a_running_start_is_asked_again_at_the_pacing_floor`
- `a_peers_starts_are_removed_when_the_peer_becomes_unreachable`

## TODO

- [x] Record initial discovery (`2026-12-20-start-tab-peer-starts-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (orchestrator for the operator, 2026-12-20; owner-scoping red added)
- [x] TDD Red — write failing unit/integration tests (the feed tests are the unit level; doubles at the peer seam)
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Technical Debt & Production Readiness

_(populated during development)_

## Decisions & Trade-offs

- **An unreachable peer's starts are removed**, one `start_removed` each beside the `unreachable`
  event, and come back when it answers — as its sessions do.
- **Floor pacing only while a peer holds a running start**: keeps the peer fan-out cost unchanged in
  the common case; a running peer start's latest line lags ≤ ~15 s (accepted — the tab reads the peer
  directly and live).

## Refactoring Needed

_(populated by validation phases)_

## Validation Results

**Red state (contract commit, 2026-12-20)** — PR [#1283](https://github.com/uppin/tddy-coder/pull/1283):

- `./dev cargo check --all-targets -p tddy-agent-launch -p tddy-daemon-rpc` — clean.
- `./dev cargo clippy -p tddy-agent-launch -p tddy-daemon-rpc --all-targets` — no finding in either
  package. `-D warnings` cannot run on this base: `tddy-session-activity/src/session_deletion.rs:10`
  (unused `tddy_fs::Fs` import) fails it, which is a pre-existing problem not touched here.
- `./dev cargo test -p tddy-agent-launch --test session_list_feed_acceptance` — the 4 new tests fail
  (no peer start in the snapshot, no `start_upsert` / `start_removed`, pacing `[15,30,60,60]` instead
  of `15 × 11`); n3's own 3 start reds fail as on its branch; the other 12 pass.
- `./dev cargo test -p tddy-daemon-rpc --test peer_session_starts_acceptance` — 4/4 fail at "host-a
  lists host-b's start" (no starts listed).

Every red also needs n3 (#1275) green: the feed tests drive n3's `new_with_starts` /
`watch(.., include_starts)`, and the rpc tests need host-b to list its own starts.
