# 2026-12-19 — Forward timeouts reach the codebase-connection watcher (#deaf-peer 4/5, PR #1261)

**Type:** Fix · **Packages:** `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-daemon-livekit`

A split session's codebase host that stops answering is shown disconnected. The common room's
deadline used to drop the forwarder's future first, so the LiveKit forwarder never recorded the
silence and the watcher kept the host as connected.

- **Port hook.** `PeerForwarder::on_deadline_elapsed(peer_id, &Status)` (default no-op):
  the caller's deadline expired on a call to that peer and the call was dropped unanswered.
- **Kernel reports.** `CommonRoom::forward_to_peer_within` and `open_relayed_stream` call the
  hook on their deadline's `Elapsed` arm with the same `DEADLINE_EXCEEDED` status the caller gets.
- **LiveKit records.** `LiveKitPeerForwarder::on_deadline_elapsed` routes through
  `report_outcome`, whose `DeadlineExceeded` arm calls `on_unanswered` — so the
  codebase-connection watcher announces the peer disconnected.
- **Out of scope, unchanged:** the deadline text (n3 #1259 owns it), watcher debounce and
  transitions, and mid-stream relay idle — a peer that opens then goes quiet is still not
  reported, recorded in
  [the todo](../todo/2026-12-19-deaf-peer-relay-idle-unreported.md).

Tests stay in memory: the kernel's scripted fake records reported deadlines (unary, stream-open,
answered-guard), and the forwarder test drives the hook against a real watcher with an empty
room slot — no LiveKit. Scoped runs: kernel + extensions 336 passed / 0 failed,
`livekit_peer_forwarder` 1 / 0; clippy `-D warnings` and `fmt --check` clean. File lengths:
`peer_forwarder.rs` 76 → 84, `peer_forwarding.rs` 339 → 343, `livekit_peer_forwarder.rs`
165 → 170 production lines.

Prerequisite
[2026-10-24-peer-forwarding-tests-use-livekit-below-the-binary-boundary](../todo/2026-10-24-peer-forwarding-tests-use-livekit-below-the-binary-boundary.md)
is **not** resolved here — this node follows its in-memory direction without building the shared
testkit crate, migrating suites, or removing re-exports — so the entry stays. Code issues in the
touched packages (kernel 2, livekit 2) name none of the touched files; left in place.

Docs: [livekit-peer-discovery.md](../../ft/daemon/livekit-peer-discovery.md#forwarding-transport)
(§ Forwarding transport — elapsed deadlines reach the watcher),
[remote-managed-worktree.md](../../ft/daemon/remote-managed-worktree.md#tool-dispatch)
(§ Tool dispatch — a silent codebase host is shown disconnected).
