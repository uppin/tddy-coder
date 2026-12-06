# 2026-12-06 — A session's hosts roster emits watchable `host` activities

**Type:** Feature

The eighth node of the `#host-roster` streak ([#1127](https://github.com/uppin/tddy-coder/pull/1127)):
the roster's changes become the `host` activities of the roster owner's own session.

- **`src/activity.rs`** — `HostRef` and the ten-sub-type `HostEvent`; `host_event_text` with the
  ten operator-facing forms (UTC `HH:MM` times, stopwatch durations, `host <label> (<kind>) …`);
  `host_activity` building the `SessionNotification` (source `Host`, kind `Activity` — a host
  change reports progress, it does not say the session is blocked); `diff_roster_views` with
  `UnreachableDebounce`: deadline appear / move-later / move-earlier / disappear, `Started` /
  `Stopped` on *reaching* the power state once per transition, an outage told once 15 s
  (`DEFAULT_UNREACHABLE_DEBOUNCE_MS`) after its earliest sight and closed with `Reachable` naming
  how long it lasted, hosts on one side only silent, `Unknown` neither outage nor recovery,
  debounce state pruned of hosts that left; `HostActivityPublisher::spawn` subscribing to roster
  updates and `host_start`/`host_stop` task endings, diffing per session, telling a manual add and
  skipping cancelled tasks. Subscriptions are taken synchronously in `spawn` — a spawned body is
  first polled only when its caller yields, and a roster update sent in between would be lost.
  Timestamps come from the roster's clock, so the manual clock times the notifications too.
- **`src/session_owners.rs`** — `ConfiguredSessionOwners`: the configured OS users read fresh at
  every lookup, each user's sessions base through `SessionsBaseOf`, and the first user whose
  `unified_session_dir_path(base, session_id)` is a directory owns the session; the label from
  `resolve_session_label`, the shared rule. Works with no roster call having happened — in
  particular for a task ending after a restart.
- **`src/roster.rs`** — one `pub(crate) fn last_view_of`, so the publisher can describe a task's
  host from the session's last view; the roster, its poller and its store are untouched.

Tests: `tests/host_activity_diff_acceptance.rs` (4), `tests/host_activity_publisher_acceptance.rs`
(3, over a real roster with fake ports and a manual clock, a real `TaskRegistry`, a real bus with a
recording subscriber), `tests/session_owners.rs` (5, over tempdir sessions bases). Scoped gate
`./test -p tddy-host-roster -p tddy-session-activity` green; clippy `--all-targets -D warnings`
clean. The file-length gate flagged `activity.rs` at 608 production lines on creation —
`docs/code-issues/oversized-file-activity.md` carries the finding and the proposed three-module
split, deferred by operator instruction.
