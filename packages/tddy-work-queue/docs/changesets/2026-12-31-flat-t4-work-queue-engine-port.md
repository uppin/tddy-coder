# 2026-12-31 — The engine is a port

**Type:** Refactor

- `api/engine.rs` holds `WorkQueueEngine`; the values it takes moved into `api/`.
- `port.rs` holds `LocalWorkQueueEngine`.
- `schedule_runner` moved to `tddy-daemon-rpc`.

Node n72b of `#flat-t4` (#1634).
