# 2026-12-31 — The work queue's engine is injected behind a port

**Type:** Refactor (#1634, `#flat-t4` n72b, second of two)

- `tddy-work-queue/api` has the port `WorkQueueEngine` (`QueueItems`, `QueueBranches`, `QueueReads`,
  `QueueLanding`) and the values it takes; `tddy-work-queue` implements it as
  `port::LocalWorkQueueEngine`.
- `tddy-daemon` injects it with `RpcHandlers::attach_work_queue_engine`. A host with none attached
  refuses a stack operation by name; there is no fallback.
- `tddy-daemon-rpc` names only the api and the rules. `ScheduleRunner` moved to it, its only user,
  and ten suites that run the real engine moved to its wiring-test part.
- Allowlist row P152 (`tddy-daemon-rpc` -> `tddy-work-queue`) is cut.
