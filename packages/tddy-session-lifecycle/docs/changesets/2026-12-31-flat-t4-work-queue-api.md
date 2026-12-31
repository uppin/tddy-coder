# 2026-12-31 — The work queue handler is named from its interface

**Type:** Refactor

- `WorkQueueHandler` is named from `tddy_work_queue_api`; the Bazel edge to the `tddy-work-queue`
  implementation is gone. No behaviour change.

Node n72 of `#flat-t4` (#1633).
