# Opening a model loop through a port grew three over-budget files

**Status:** Open
**Recorded:** 2026-12-31, PR #1666 (`#flat-t4` 61), `/pr-wrap` file-length gate

- `packages/tddy-session-lifecycle/src/connection_service/svc_host_builders.rs`: 552 → 564 production lines
- `packages/tddy-session-agents/src/service.rs`: 1,610 → 1,612 production lines
- `packages/tddy-daemon/src/runtime/mount_host.rs`: 687 → 688 production lines

The budget is 500. The growth is one builder, one wiring line and rustfmt's wrapping of two longer
paths; a split is a restructuring job of its own, recorded in each crate's `docs/code-issues/`.
