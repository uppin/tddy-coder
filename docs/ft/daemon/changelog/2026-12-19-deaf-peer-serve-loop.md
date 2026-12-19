# 2026-12-19 — The daemon's RPC participant keeps serving when a peer leaves

- **A departed peer no longer silences the daemon.** When a peer leaves the common room, the daemon
  releases what it held for that peer without pausing its handling of other peers, even if one of
  that peer's calls is stuck. A call that cannot be stopped is left running and logged by its
  service and method.
- **A peer that reconnects keeps its new calls.**
- **A stalled RPC loop is logged.** An event held longer than 10 s is reported with its kind, how
  long it has been held and how many events are queued behind it; an idle room reports nothing.

Feature doc: [livekit-peer-discovery.md](../livekit-peer-discovery.md#rpc-participant-availability). PR #1258.
