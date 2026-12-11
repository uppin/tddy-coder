# 2026-12-11 — `StopCause::Shutdown` for the shutdown's termination tasks

**Type:** Fix
**PR:** [#1194](https://github.com/uppin/tddy-coder/pull/1194) (`#hard-stop` 3/5)

`StopCause` gains the `Shutdown` variant (label `shutdown`), carried by the
termination tasks a daemon shutdown issues for every agent that dies with it.
The task body, the grace and the capture are untouched — only consumed.
File-length note: `terminate_task.rs` 592 → 595 production lines (+3 for this
variant), recorded in `docs/code-issues/oversized-file-terminate-task.md`, split
deferred to a post-stack follow-up (n1 owns the task, the stack is open).
