# 2026-12-06 — The terminal claim retries instead of going quiet

**Type:** Bug Fix

`useTerminalControl`'s auto-claim is a loop now: while nobody holds the lease it re-issues
`ClaimTerminalControl` (`steal:false`) on a capped exponential back-off (1 s doubling to 30 s,
±50% jitter, the shared `retryBackoffMs`) until the claim is granted or the daemon names a
holder — which stops the loop, a `steal:false` claim cannot win against one. It restarts on
session change, on a replaced connection (the effect's own keys), and when the lease feed
reports the lease free after a holder was named. Every claim RPC — the auto-claim's and the
manual steal's alike — is bounded by a 10 s timeout (`DEADLINE_EXCEEDED`), so a hung daemon
fails the attempt like any other failure; the wire call is aborted at the timeout too.

`TerminalControlState` carries `failure`: why the last auto-claim attempt failed while the
holder was unknown, cleared once a claim is granted or a holder is named. The lease watch
(`watchControlLease`) re-subscribes with the same capped back-off and jitter when its stream
ends — cleanly or with an error — instead of leaving the control state stale until a reload,
and folds each event into the state as it stands (`applyTerminalControlEvent` takes the
previous state).

Feature: [docs/ft/web/session-drawer.md](../../../docs/ft/web/session-drawer.md) § Terminal
Control; lease semantics: [docs/ft/daemon/terminal-sessions.md](../../../docs/ft/daemon/terminal-sessions.md).
