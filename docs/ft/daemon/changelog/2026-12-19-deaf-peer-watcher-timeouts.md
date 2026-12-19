# 2026-12-19 — A codebase host that stops answering is shown disconnected

- **A silent peer is reported, not just timed out.** When a forward to a peer goes unanswered —
  a call, or opening a stream, that outlives the forward deadline — the daemon records that peer
  as unanswered, and a split session's codebase host that stops answering is shown disconnected.
- **The deadline text is unchanged.** What changed is who hears about the silence.

Feature docs: [livekit-peer-discovery.md](../livekit-peer-discovery.md#forwarding-transport),
[remote-managed-worktree.md](../remote-managed-worktree.md#tool-dispatch). PR #1261.
