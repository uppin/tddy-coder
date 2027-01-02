# 2027-01-02 — Nothing a language server writes is lost

**Type:** Fix

The client reads a server's output from a queue of its own. It used to read the task's output channel,
which keeps the last 256 pieces and drops older ones when a subscriber falls behind. A dropped piece cost
more than itself: what followed no longer started at a message, so no later answer was recognised, and a
request waited for a server that had answered and gone idle.

When the queue is full the output stays in the server's pipe, so a server that writes faster than the
client reads is slowed down. The task's output channel still carries the same output for whoever watches it.

The client copies a launch's settings only to answer a `workspace/configuration` request. It copied them
for every message before, which for a Bazel workspace is megabytes each time, and that was what put it
behind a server reporting its progress.
