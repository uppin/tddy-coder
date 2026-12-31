# 2026-12-31 — The work queue service adapter lives beside its handler

**Type:** Refactor

- `work_queue/service.rs` holds `WorkQueueServiceImpl` and `build_pr_stack_entry`, moved from
  `tddy-work-queue`; `trunk_branch_of` moved into `work_queue/lineage.rs`.
- The queue's decisions are named from `tddy-work-queue-rules`, its contract from the api.

Node n72 of `#flat-t4` (#1633).
