# 2027-01-02 — A stopping daemon undoes its apply

**Type:** Fix

On SIGTERM the daemon cancels its requests and waits for an apply to undo itself before it exits
(`runs.rs`). Before, shutdown relied on the closed streams to end a run, and a run in its compile gate never
noticed: the gate's progress was not sent to the caller. It is sent now, so a long gate is no longer silent
either.

Reference: [code-index-service.md](../code-index-service.md#a-run-that-fails-and-a-daemon-that-stops).
