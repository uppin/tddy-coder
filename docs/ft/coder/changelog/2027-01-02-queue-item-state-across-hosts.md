# 2027-01-02 — A session's state reaches its work item on another daemon, retried and never dropped

When the queue that holds a session's work item lives on another daemon, the session's daemon now sends the
state to it by a direct, acknowledged call and keeps it in a durable outbox until the queue's host answers:
the latest state per item and signal, retried from 1 s to 60 s, applied once however often it is sent, and a
route that fails for two minutes is announced on the sessions it concerns (and again when it recovers). A
session started from another host's orchestrator names its item by its session. See
[pr-stacking.md § Item state across hosts](../pr-stacking.md#item-state-across-hosts-added-2027-01-02-queue-truth-412).
