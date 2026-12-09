# 2026-12-08 — A session whose target cannot be asked lists as unreachable, never live

**Type:** Bug Fix · `#live-truth` 3/5, PR [#1182](https://github.com/uppin/tddy-coder/pull/1182)

The live-set assemblies carry the unreachable set beside the live one: the signal-path assembly and
the session lister (`session_list_feed_ports`) both add `with_unreachable`, so a listing derives
`liveness` off the watcher's unreachable holds and `SignalSession`'s held set stays live-only.
