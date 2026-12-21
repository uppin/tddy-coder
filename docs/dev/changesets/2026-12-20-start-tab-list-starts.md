# 2026-12-20 — The session list carries the starts still becoming sessions

**Type:** Feature · **PR:** [#1275](https://github.com/uppin/tddy-coder/pull/1275) (`#start-tab` 3/8)

With `include_starts`, `ListSessions` and `WatchSessions` answer the caller's `start_session`
tasks on this host as `SessionStartEntry`s (state, latest log line, error, created session),
hide a succeeded start once its session is in the same listing, and re-list on start-task
registry events and (at most once a second per start) on a running start's new log line.
`DismissSessionStart` forgets a finished, unsuccessful start. Callers that do not ask for
starts see no change; peers' starts are not listed (that is `#start-tab` 6/8).

The wire surface is in `tddy-service` (`session.proto`: `SessionStartState`,
`SessionStartEntry`, `SessionStartRemoved`, `include_starts` on both list requests, `starts`
on both answers, `start_upsert` / `start_removed` events, and the `DismissSessionStart` RPC;
the generated TypeScript is regenerated, rebased onto master and regenerated again so it also
carries master's `STEP_VAULT_UNLOCK`). `tddy-task` gains `TaskRegistry::forget` (remove plus
dropping the kept record). `tddy-agent-launch` gains `session_list_starts` (`StartLister`,
`RegistryStartLister`, `start_entry_of`, `starts_still_becoming_sessions`, the start nudger)
and `session_start_dismiss`; the feed gains start state, `watch(include_peers, include_starts)`
and start diffing. `tddy-session-lifecycle` wires `dismiss_session_start` through every
`SessionService` impl, and `DismissSessionStart` is registered in the unbundle residual list.

Acceptance: `tddy-session-lifecycle/tests/session_list_starts_acceptance.rs` (8 tests over a
real streamed start, including the cancelled-start case), the new feed and entry tests in
`tddy-agent-launch` (`session_list_feed_acceptance`, `session_list_starts`), and
`forgetting_a_kept_task_removes_it_and_its_stored_record` in `tddy-task`. CI on the pre-wrap
head `f34597313`: Rust tests 16030/16030, Rust e2e 591/591, web shards pass, LiveKit e2e
83/83.

Backlog: no `docs/dev/todo/` entry is deleted by this wrap. The feed-budget entry
(`2026-12-06-session-list-feed-over-the-file-length-budget.md`, ⚠ DURING) stays open with a
new measurement row: the changeset targeted at most 40 added lines in `session_list_feed.rs`;
the rebased PR adds 49 gross (53 before the wrap trim, which folded the snapshot's start
clone into one expression and tightened two doc comments) for 521 → 561 production lines.
The remainder is the feed's unavoidable start wiring (state, the `watch` flag, snapshot and
filtering); splitting the file here would collide with `#start-tab` 6/8, which touches the
same feed files, so the decomposition stays with that entry for the post-stack sweep. The
other two ⚠ DURING prerequisites stay as recorded: the drawer watchdog entry and the
start-args parity entry are unrelated and untouched, and the `handle_rpc` complexity record
(below) was not touched by this PR — the new RPC is dispatched in
`svc_session_lifecycle_ports.rs` and `handler.rs`, not in `daemon_rpc_handler.rs`.

Code issues: none is claimed by this PR and none is closed by it. The file-length gate over
the rebased range measured, in production lines: `session_list_feed.rs` 521 → 561 (already
over budget, grown — recorded in the backlog entry above, split deferred to the post-stack
sweep); `session_coordinate_handlers.rs` 511 → 523 (already over, grown — new row in its
existing record, same sweep); `test_util.rs` 544 → 554 (already over, grown by the dismiss
stub — new row in its existing record); and
`svc_session_lifecycle_ports.rs` 498 → 514, which this PR pushed past 500 — recorded as
`packages/tddy-session-lifecycle/docs/code-issues/oversized-file-svc-session-lifecycle-ports.md`
and deferred to the same sweep, because every `#start-tab` node wires its RPC through that
file and a split now would cascade through the stack. `handler.rs` grew 137 → 149 and stays
under budget. Splitting any of these in this PR was not done: the stack rule records the
finding and defers the split to a follow-up branch after the stack lands.
