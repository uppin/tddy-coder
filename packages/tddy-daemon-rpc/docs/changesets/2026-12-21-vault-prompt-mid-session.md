# 2026-12-21 — Work tools settle the vault; stack tools move out

**Type:** Feature

`DaemonStackTools` and its port move out of `work_queue_tools.rs` into
`work_queue_tools/stack_tools.rs` (mechanical, two `restructure` plans, no behaviour change:
347 total lines, down from 527–529 — the oversized-file record for that file is deleted at this
wrap). Async pre-gates before `run_blocking` in the work-item git tools' token
closures and in `DaemonStackTools`, asking the calling session's owner mid-session;
background callers stay `FailFast`.

Cross-package scope: [`2026-12-21-vault-prompt-mid-session.md`](../../../../docs/dev/changesets/2026-12-21-vault-prompt-mid-session.md).
