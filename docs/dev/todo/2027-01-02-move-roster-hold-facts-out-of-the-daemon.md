# 2027-01-02 — Move the roster-fed hold facts out of `tddy-daemon`

**Category:** Deferred from `#queue-truth` 6/12
**Source:** `readiness-limits` changeset (PR #1702)

`tddy-daemon/src/runtime/queue_sync/holds.rs` implements two ports — `RosterHoldFacts`
(`HoldFactsSource`, over `HostRoster::view`) and `HoldsRefresh` for `QueueSyncHost` — and runs the refresh
loop. `tddy-daemon/CLAUDE.md` puts port implementations in the crate that owns the port or the type, not in the
composition root. It is registered as wiring in `tests/unbundle_endpoint.rs` beside `queue_sync.rs` and
`queue_sync/target_state.rs`, which already hold port implementations of the same family.

**Why deferred:** the facts adapter belongs in `tddy-session-lifecycle`'s `queue_state_sync` (beside
`ChangesetItemResolver` and `TargetMonitors`), but that crate reaches the roster only through `tddy-host-roster`'s
`api` (`HostRosterPort`, proto-shaped), not `HostRoster`, whose update feed the refresh loop subscribes to. Moving
it means choosing between widening that dependency and reading the roster through the port, and the PR that
delivered the holds was built on a host that could compile neither.

**What would close it:** implement `HoldFactsSource` over `HostRosterPort` in `queue_state_sync`, leave in the
daemon only the `attach_*` calls and the roster-update subscription, and remove `holds.rs` from the wiring list in
`unbundle_endpoint.rs`.
