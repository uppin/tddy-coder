# 2026-12-31 — Stack operations run through an injected engine

**Type:** Refactor

- `RpcHandlers::attach_work_queue_engine` hands in the engine; without one a stack operation is refused.
- The crate no longer depends on `tddy-work-queue`'s implementation under Bazel (P152).
- Suites on the real engine moved to `whole/wiring-tests/`.

Node n72b of `#flat-t4` (#1634).
