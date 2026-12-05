# 2026-12-05 — The peer-discovery loop never replays missed ticks or stalls a runtime worker

**Type:** Fix · **PR:** #1136 (`#bounds` 4/13)

The common-room discovery loop's 500 ms sync tick skips missed ticks instead of bursting them, so a stall is followed by one sync, not dozens. An announcement from the codebase-connection watcher no longer holds the tick until every notification subscriber has delivered: deliveries go to the watcher's own ordered delivery thread, and the caller waits at most `CodebaseConnectionWatcher::OFFER_WAIT` (250 ms). Fast subscribers still complete within the call; a subscriber delivering over a slow network (the operator chat channel) finishes in the background and no longer stalls the tick.

The host-registry snapshot write stays on the worker: it runs only on a real transition, and its code documents why it is not moved.
