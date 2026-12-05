# Changeset: the sessions drawer follows a pushed session list instead of polling it

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — proto contract change (new RPC + messages, committed TS regen, closed-world tripwire), daemon concurrency (one shared feed, per-peer pacing, diffing, fan-out), stream reconnect in the web; operator kept it one node
**Streak**: `#bounds` 6/13 — `feature/bounds/watch-sessions`
**PR**: #1138 — https://github.com/uppin/tddy-coder/pull/1138
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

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

- Proto (`packages/tddy-service/proto/session.proto`): `WatchSessions`, `WatchSessionsRequest`, `SessionListEvent` (oneof `snapshot` / `upsert` (a `SessionEntry`) / `removed` / `unreachable`), `SessionListSnapshot`, `SessionRemoved`, `UnreachableSessionHosts`; committed TS regeneration (`tddy-client-web`, `tddy-rust-typescript-tests`); `#[allow(clippy::large_enum_variant)]` on the generated `session` module.
- `tddy_agent_launch::session_list_feed::{SessionListFeed, SessionLister, PeerSessionLister, FeedPacing, SessionListEvents}`.
- `SessionHandler::watch_sessions` (`tddy_session_lifecycle::SessionListEventStream`) and its implementation on `DaemonSessionHost` over one feed per OS user; the `SessionService` plumbing (`SessionServiceImpl`, `DaemonSessionHost`, `TestDaemon`, the `tddy-tools-cli` test fixture).
- `SessionManager::{setWatcher, setVisible}`, `SessionWatcher`, `WatchReconnect`, `DEFAULT_WATCH_RECONNECT`, `SessionManagerOptions` (`packages/tddy-session-web/src/sessionManager.ts`) and `useSessionManager` following the stream.
- A host that answers `WatchSessions` with `Unimplemented` is shown as needing an upgrade, named, with no sessions — **no fallback to `ListSessions` polling** (operator, 2026-12-04).
- Tripwire entries (`RESIDUAL_METHODS` 29→30, `SESSION_METHODS` 9→10).

## Boundaries

- `ListSessions` stays as is (tools, create-session catalogs, one-shot callers).
- The three streams in TODO 2026-10-23 are not migrated.

## Placement

**Streak:** `#bounds` — n6 of 13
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
**Concurrent with:** n1, n2, n3, n4, n5
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

## Scope

- [x] Proto + regen + tripwire
- [x] Feed (local) with diffing and fan-out
- [x] Shared paced peer listings
- [x] Handler
- [x] Drawer follows the stream; reconnect helper; hidden-tab handling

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

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `TODO(watch-sessions)` bodies; do not
rename or re-shape the surface. Rust: build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`. Web: `./dev bun run local-registry-install` (never
plain `bun install`). The proto and its committed TS are already in place — do not regenerate unless you
change the proto (then `./dev scripts/generated-code.sh write packages/tddy-client-web
packages/tddy-rust-typescript-tests` and commit the result).

1. **The feed** — `packages/tddy-agent-launch/src/session_list_feed.rs`.
   - On the first `watch`, spawn **one** listing task for the feed (keep its `JoinHandle`; abort it in
     `Drop` and when the last watcher is gone). State: the current list keyed by
     `(daemon_instance_id, session_id)`, the unreachable set, a `tokio::sync::broadcast` of change
     events (capacity e.g. 256), and a `tokio::sync::Notify` for `nudge`.
   - `watch(include_peers)`: subscribe to the broadcast, then yield a `snapshot` built from the current
     state (this host's sessions, plus peers' when `include_peers`, in this host's order then each
     peer's), then forward broadcast events (filter out peer events for a watcher without peers). A
     watcher that lags the broadcast (`RecvError::Lagged`) gets a fresh `snapshot` instead of the lost
     events. Use `async_stream` only if it is already a dependency; otherwise `futures_util::stream::unfold`.
   - The task: list this host at start, then whenever `nudge` fires or `pacing.own_fallback` elapses
     (`tokio::select!` on `notify.notified()` and a `sleep`); diff against the state — new or changed
     entries → `upsert`, missing → `removed`. Peers are listed only while some watcher wants peers: per
     peer a next-due time starting at `pacing.peer_first`, doubling per unchanged answer up to
     `pacing.peer_max`, back to `peer_first` on a change. A failed peer answer goes into the unreachable
     set (`unreachable` event when the set changes) and keeps its pacing.
   → `./dev cargo test -p tddy-agent-launch --test session_list_feed_acceptance`
2. **Production ports** — same crate. `SessionLister` for one OS user: the body of
   `LaunchSessions::list_sessions_at_session_coordinate` (`session_coordinate_handlers.rs:50`) without
   the peers — extract the "read and enrich this host's sessions" part into a function both use.
   `PeerSessionLister`: `peers()` = `routing.eligible_instance_ids()` minus this host;
   `list_peer` = one `rpc_served_by_peer::<_, ListSessionsResponse>(SESSION_SERVICE, "ListSessions",
   peer, &ListSessionsRequest { session_token, include_peers: false })` keeping only rows naming that
   peer (as `peer_session_listing.rs` does). The token: the newest subscribed watcher's.
3. **One feed per OS user, and nudges** — add a `SessionListFeeds` registry (a `Mutex<HashMap<os_user,
   Weak<SessionListFeed>>>`) on `LaunchSessions`. Nudge the user's feed from the
   `SessionNotificationBus` (a subscriber that calls `nudge` for the session's user) and from a
   `notify`-crate watcher on the user's sessions directory (debounced, e.g. 250 ms) — `notify` is
   already used by `tddy-daemon-rpc/src/work_queue/queue_changes.rs`; copy its setup.
4. **The RPC** — override `SessionHandler::watch_sessions` on `DaemonSessionHost`
   (`packages/tddy-session-lifecycle/src/connection_service/svc_session_lifecycle_ports.rs`):
   authenticate like `ListSessions`, get the user's feed, map its stream to `Ok(event)`.
5. **The drawer** — `packages/tddy-session-web/src/sessionManager.ts`.
   - `setWatcher(w)`: abort any open stream; if `w`, open it (`AbortController`), stop the poll interval
     and ignore `refresh()` while it is open; for each event: `snapshot` → replace
     `selectedHostSessions`; `upsert` → replace-or-add by `sessionId`+`daemonInstanceId`; `removed` →
     drop; `unreachable` → keep for display if the screen shows it (it may ignore it); every event clears
     `loadError` and calls `recompute()`.
   - On a stream error: if it is a `ConnectError` with `code === Code.Unimplemented`, set `loadError` to a
     text that names the host (`this.selectedInstanceId`) and says it needs an upgrade to list sessions,
     set `selectedHostSessions = []`, recompute, and **do not** reconnect or poll. Any other error: set
     `loadError` to `rpcFailureText(err)` and reopen after the `WatchReconnect` delay (doubling from
     `firstMs` to `maxMs`, reset on the first event).
   - `setVisible(false)` aborts the stream; `setVisible(true)` reopens it (fresh snapshot).
   - `useSessionManager`: pass `(signal) => client.watchSessions({ sessionToken, includePeers: true },
     { signal })` to `setWatcher`; drive `setVisible` from `document.visibilityState` /
     `visibilitychange`. Use `useHostLabel` to turn the id in the upgrade text into the host's label if
     the text is built in the hook.
   → `./dev bun test packages/tddy-session-web/src/sessionManager.test.ts`
6. **Cypress backend** — the drawer specs mount over an in-memory RPC backend
   (`packages/tddy-web/cypress/support/rpc/…`, `daemonSessionHostBackend.ts`); give it a `watchSessions`
   that streams the same sessions its `listSessions` returns, so the existing specs keep passing.
7. **Gates** — `./test -p tddy-agent-launch -p tddy-session-lifecycle -p tddy-service`; the bun tests;
   the drawer Cypress specs (unsandboxed Bash); clippy `--no-deps` on the four Rust crates.

Do **not**: add a polling fallback for hosts without `WatchSessions` (operator, 2026-12-04), change
`ListSessions`, or migrate the three streams in `docs/dev/todo/2026-10-23-session-status-streams-do-not-reconnect.md`.

## Implementation Milestones

- [x] Proto + regen + tripwire
- [x] Feed + tests
- [x] Peer pacing + tests
- [x] Handler + acceptance test
- [x] Web + Cypress

## Testing Plan

Rust: feed acceptance tests with an injected session source and peer listing doubles under paused time;
one handler acceptance test through `SessionService`. Web: Cypress component test of the drawer with
`mountWithRpc` + `anInMemoryRpcBackend` streaming events and failing once; bun unit test of the reconnect
helper.

## Acceptance Tests

Approved by the operator 2026-12-04.

**tddy-agent-launch** — `packages/tddy-agent-launch/tests/session_list_feed_acceptance.rs` (paused time, port fakes)
- `a_watcher_receives_a_snapshot_then_an_upsert_when_a_session_starts` — ❌
- `a_changed_session_is_pushed_as_an_upsert_of_its_new_entry` — ❌
- `a_deleted_session_is_pushed_as_a_removal` — ❌
- `a_change_nobody_announced_is_pushed_within_the_fallback_interval` — ❌
- `a_watcher_with_peers_gets_the_peers_sessions_in_its_snapshot` — ❌
- `two_watchers_cause_one_listing_of_each_peer_per_interval` — ❌
- `an_unchanged_peer_is_listed_less_often_up_to_sixty_seconds` — ❌

**tddy-session-web** — `packages/tddy-session-web/src/sessionManager.test.ts` (bun; appended to the existing 9)
- `SessionManager following WatchSessions › lists the snapshot and applies the upserts and removals that follow it` — ❌
- `… › makes no ListSessions call while its watch is open` — ❌
- `… › shows why a failed watch stopped, opens it again and clears the error on the next event` — ❌
- `… › closes its watch while the tab is hidden and opens a fresh one when shown again` — ❌
- `SessionManager watching a host that does not serve WatchSessions › says the host needs an upgrade, naming it, and lists no sessions — without falling back to ListSessions` — ❌

**tddy-service** — `packages/tddy-service/tests/unbundle_service_split.rs`: passes with `WatchSessions` registered.

Regression gates: the existing drawer Cypress specs (`SessionsDrawerVisibleErrorsAcceptance.cy.tsx` and siblings) — their in-memory backend must serve `watchSessions` once the drawer follows it.

## Technical Debt & Production Readiness

- **Link revisions (6h):** (1) web behaviour specified with bun tests on `SessionManager` rather than a new
  Cypress spec; (2) acceptance at the feed level (ports + paused time) rather than through a lifecycle
  harness — the handler wiring is covered by the tripwire and the compiler; (3) **no polling fallback** for a
  host without `WatchSessions` — it is shown as needing an upgrade, named, with no sessions (operator,
  2026-12-04; test added); (4) `#[allow(clippy::large_enum_variant)]` on the generated `session` module.
  `SessionHandler::watch_sessions` has a default body answering `Unimplemented`, so non-daemon implementors
  need no change. Still standalone.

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

2026-12-05: diff against `origin/master` contains only this PR's files; every `## Scope` item is
implemented and no `TODO(watch-sessions)` body remains (the trait default in `handler.rs` stays
`Unimplemented` for non-daemon hosts, as planned). Gates: feed acceptance 7/7, service tripwire
29/29, bun `sessionManager.test.ts` 14/14, Cypress `SessionsDrawerAcceptance` 23/23 and
`SessionsDrawerVisibleErrorsAcceptance` 19/19. Scoped `tddy-session-lifecycle` run shows only
environmental failures on this Mac (`/tmp` vs `/private/tmp` canonicalisation, BSD `cat`,
unbuilt helper binaries) in suites this change does not touch; CI is the authority there.
Deviations: none against the plan. The two `VisibleErrors` poll tests were migrated to stream
mechanics with equal assertions (operator-approved); recorded for the PR body.

### /validate-tests

_(not run)_

### /validate-prod-ready

_(not run)_

### /analyze-clean-code

_(not run)_

## Decisions & Trade-offs

- **One node at complexity 5** (operator kept it one node, 2026-12-04): splitting the daemon RPC from the drawer would ship an unused endpoint or a half-migrated drawer.
- **No polling fallback** (operator, 2026-12-04): a host without `WatchSessions` is shown as needing an upgrade, never silently polled — the repo forbids fallbacks without consent.
- **Feed-level acceptance, bun unit tests for the drawer** (operator-approved pass-2 revisions): the behaviour lives in the feed and the store; the handler wiring is covered by the tripwire and the compiler; existing Cypress specs remain the component gate.
- **Peers paced 15 s → 60 s** while unchanged; a peer's own session changes are not pushed across hosts in this node (that would need a forwarded stream per peer — the rejected option).

## Restructuring

Engine-driven decomposition (`tddy-tools restructure`, warm index daemon) of the two
`tddy-agent-launch` files this PR pushed past 500 production lines (counted to the first
`#[cfg(test)]` with the `awk` gate from the PR-wrap file-length check). No moved code was
written by hand. Plans were anchored with `restructure anchors` (emitted JSON pasted, never
hand-written ranges), proven with `restructure check --deep`, applied, and checked with
`restructure verify --against HEAD`.

| File | Before | After | Result |
|---|---|---|---|
| `packages/tddy-agent-launch/src/session_coordinate_handlers.rs` | 535 | 497 | ✅ Under 500 |
| `packages/tddy-agent-launch/src/session_list_feed_ports.rs` (destination) | 276 | 314 | — |
| `packages/tddy-agent-launch/src/session_list_feed.rs` | 528 | 302 | ✅ Under 500 |
| `packages/tddy-agent-launch/src/session_list_feed_task.rs` (destination) | — | 235 | ✅ Under 500 |

**Applied (plan 1, `move_impl_members`):** the `LaunchSessions` WatchSessions-feed helpers
`os_user_for_token`, `sessions_base_for_os_user` and `list_own_sessions_for_user` moved from
`session_coordinate_handlers.rs` into the existing `session_list_feed_ports.rs`, the module
that consumes them (`SessionListFeeds` / `OwnSessionLister` live there). They remain methods
on `LaunchSessions`, so no caller changed. The companion `move_item` of the free fn
`read_and_enrich_own_sessions` was dropped from the plan: the three methods alone bring the
file to 497, and that `move_item` is blocked by the engine defect below.

**Applied (plan 2, `move_item`, after the test-module normalization):** the
`#[path]`-mounted test modules that broke the engine's crate-wide caller survey were first
mounted in the standard layout (commit `81a2db424`); the engine defect record stays open as
its own item: [2026-12-05-restructure-move-item-ignores-path-attr.md](../todo/2026-12-05-restructure-move-item-ignores-path-attr.md).
One `move_item` plan (two operations, anchors emitted by `restructure anchors`) then moved
the listing-task half of `session_list_feed.rs` into the new sibling module
`session_list_feed_task.rs`: op 1 moved `PeerPacingState` with `name: session_list_feed_task`
(creating the module), op 2 moved `key`, `diff_events`, `send_all`, `list_own`,
`peer_entries`, `set_peer_entries`, `list_peer`, `PeerOutcome` and `listing_task` into it,
both with `reexport: none`. No moved code was written by hand; the engine widened the
feed's shared state (`FeedState`, `BroadcastItem`, the `SessionListFeed` fields the task
reads, and `peer_watcher_count`) to `pub(crate)` and wrote the `use`/`mod` lines. A plain
two-operation `restructure check --deep` cannot see the module the first operation
creates, so the second operation was proven by `restructure apply --dry-run` resolving
2 of 2 operations sequentially; the real apply then applied 2 of 2. Layout now: public
surface (`SessionListFeed`, `SessionLister`, `PeerSessionLister`, `FeedPacing`,
`SessionListEvents`) in `session_list_feed.rs` (302 production lines), the listing task
and its diff/pacing helpers in `session_list_feed_task.rs` (235 production lines).

**Verification:** green baseline before the moves (feed acceptance 7/7, `tddy-agent-launch`
lib 469) and after plan 2: `cargo test -p tddy-agent-launch --test
session_list_feed_acceptance` 7/7, `--lib` 469 passed; `cargo clippy -p tddy-agent-launch
--all-targets --no-deps -- -D warnings` clean (the unused-import warning in
`tddy-session-activity` is a dependency warning, outside the `--no-deps` bar);
`cargo fmt -- --check` clean. `restructure verify --against HEAD`: every statement
accounted for (631750 before, 631750 after).

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-watch-sessions-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p tddy-service`, `./test -p tddy-agent-launch`, `./test -p tddy-session-lifecycle`, `./test -p tddy-session-web`) — verify 100% pass (local environmental failures excepted, see Validation Results)
- [x] Validate changes (/validate-changes)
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
