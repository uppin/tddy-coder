# `svc_activity_ports.rs` crossed the 500-production-line budget

**Date:** 2026-12-10
**Status:** Open

## What

`packages/tddy-session-lifecycle/src/connection_service/svc_activity_ports.rs` reached **504
production lines** (was 494) when `#key-unlock` 7/7 wired the activity service's
`SettleOwnSshKey` route (the `PeerRoutedActivity` delegation plus the
`.with_own_session_ssh_keys(...)` builder line).

## Why not split here

The operator's standing rule for this stack: no file splits outside sweep PRs, and a parent or
sibling PR in `#key-unlock` also touches the session-lifecycle connection service. A split now
would cascade conflicts through the stack's remaining diffs.

## What would close it

Split the module along its existing seams — the routing wrapper (`PeerRoutedActivity` and the
peer-route helpers) from the host answers (`activity_ports`, `answer_wait_ports`, the
`SessionsAWatchOrFollowAsksFor` / `SessionsNamedAsListSessionsNamesThem` ports) — so each side
sits under the 500-production-line budget, in a sweep PR after the `#key-unlock` stack lands.
