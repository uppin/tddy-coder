# 2026-12-05 — The sessions drawer follows WatchSessions instead of polling

**Type:** Feature · PR [#1138](https://github.com/uppin/tddy-coder/pull/1138) (`#bounds` 6/13)

`SessionManager` follows the selected host's `WatchSessions` stream (`setWatcher`,
`setVisible`): a snapshot replaces the list, upserts and removals patch it, and no
`ListSessions` call is made while the watch is open. A hidden tab closes its stream and
resubscribes on a fresh snapshot when shown. A failed stream shows why, reopens with backoff
(1 s doubling to 30 s, reset on the first event) and clears the error on the next event; a host
answering `Unimplemented` is shown as needing an upgrade, naming it, with no sessions and no
polling fallback. The Cypress in-memory backends serve `watchSessions` from the same sessions
their `listSessions` returns; the two `SessionsDrawerVisibleErrorsAcceptance` tests that drove
the old poll mechanics were migrated to stream mechanics with equal assertions. A failed
attach (and a re-attach after the terminal feed drops) retries on a bounded backoff
(`attachRetry.ts`, sharing `reconnectBackoff.ts` with the watch reconnect) rather than waiting
for the next list snapshot, which a quiet live session may never produce.
