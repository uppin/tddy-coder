# 2026-12-20 — The session list carries the starts running on peer hosts (#start-tab 6/8)

**Type:** Feature · **Packages:** `tddy-agent-launch`, `tddy-daemon-rpc` (acceptance test)
**PR:** [#1283](https://github.com/uppin/tddy-coder/pull/1283)

`ListSessions` and `WatchSessions` asked with both `include_peers` and
`include_starts` answer the caller's starts on every connected daemon, not only
this one: each peer is asked with `include_starts` in the same listing that
asks for its sessions, the one-shot answer merges the peers' starts beside this
host's own, and the feed diffs and broadcasts peers' starts like peers'
sessions. Detail:
[packages/tddy-agent-launch/docs/changesets/2026-12-20-start-tab-peer-starts.md](../../../packages/tddy-agent-launch/docs/changesets/2026-12-20-start-tab-peer-starts.md);
behaviour: [packages/tddy-service/docs/watch-sessions.md](../../../packages/tddy-service/docs/watch-sessions.md)
§ Starts in the list.

Validation at wrap ([W], 2026-12-21): the diff against the base is this PR's
own files only (three commits), no `TODO(peer-starts)` stub remains, and the
paused wrap edits were re-derived against the rebased head (two feed/coordinate
cleanups, the `watch-sessions.md` peer-starts behaviour, and the code-issue row
below). CI on the pre-wrap head `4c202f62c` is green (16117/16117). The base
`feature/start-tab/progress-tab` (#1279) has merged, but repointing to `master`
is refused while the PR is part of a registered stack (PATCH base → 422) and
#1291 still bases on this branch, so the base stays until the landing step
repoints it.

Backlog: no `docs/dev/todo/` entry is deleted by this wrap. The changeset's
prerequisite `2026-12-06-session-list-feed-over-the-file-length-budget.md`
(⚠ DURING) stays open with a new measurement row (563 → 594, below), and
`2026-10-24-peer-forwarding-tests-use-livekit-below-the-binary-boundary.md`
(ℹ answered for this node: the acceptance tests use the `InProcessPeers`
harness, no LiveKit) stays open for its own owners. Recommendation: keep both —
neither is this node's to close.

Code issues: `packages/tddy-agent-launch/docs/code-issues/oversized-file-session-coordinate-handlers.md`
is re-measured 523 → 530 and stays open, regressed by this PR's peer merge, for
the post-stack sweep — every remaining `#start-tab` node touches that file, so
its split is deferred rather than landed here. The file-length gate over the PR
range measured, in production lines: `session_list_feed.rs` 563 → 594 (already
over budget, grown by the peer-starts wiring — recorded in the backlog entry
above, split deferred to the same sweep, as the `session_list_feed.rs` family
is stack-shared); `session_list_feed_task.rs` 337 → 387,
`session_list_starts.rs` 232 → 260, `peer_session_listing.rs` 156 → 174 and
`session_list_feed_ports.rs` 334 → 339 all stay under budget. No other open
record in the touched packages was affected by this PR.
