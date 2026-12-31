# 2026-12-31 — The work queue's handler contract is an api, its rules a library

**Type:** Refactor (#1633, `#flat-t4` n72, first of two)

- `tddy-work-queue/api` (`tddy_work_queue_api`, reached as `tddy_work_queue::api`) holds
  `WorkQueueHandler`, its stream types and `WORK_QUEUE_SERVICE`.
- `tddy-work-queue/rules` (`tddy-work-queue-rules`, class library) holds what the queue decides without
  git, GitHub or a store. `tddy-work-queue` re-exports nothing of it.
- `WorkQueueServiceImpl` and `build_pr_stack_entry` moved to `tddy-daemon-rpc`;
  `tddy-session-lifecycle`'s `work_queue_rpc` re-exports are gone.
- Allowlist rows P35 (`tddy-agent-launch`) and P314 (`tddy-session-lifecycle`) are cut. P152
  (`tddy-daemon-rpc`) is n72b's.
- No behaviour change: suites moved with their assertions unchanged.
