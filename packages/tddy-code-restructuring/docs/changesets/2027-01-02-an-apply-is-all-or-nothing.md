# 2027-01-02 — An apply is all or nothing

**Type:** Feature

A run that fails or panics is undone as a whole (`runner/run_undo.rs`, `plan_store/before.rs`): files, git
index, plans, journal and ledger. The group gate no longer rolls a failed group back by itself; that rollback
is left for the resume of a killed process.

The compile gate runs in a process group of its own, and a cancel kills the group. Before, only the launcher
was killed, and the build it had started went on. The command line cancels its run on SIGTERM as on `^C`.

`api::RUN_UNDONE` is the line a run says once everything is back.

Reference: [readiness-and-gates.md](../readiness-and-gates.md#all-or-nothing).
