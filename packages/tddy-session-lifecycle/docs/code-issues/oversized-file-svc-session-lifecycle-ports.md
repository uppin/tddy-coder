# oversized-file: svc_session_lifecycle_ports.rs

**Location:** `packages/tddy-session-lifecycle/src/connection_service/svc_session_lifecycle_ports.rs`
**Category:** oversized-file
**Detected:** 2026-12-20 — `/pr-wrap` step 3.5 on PR #1275 (`#start-tab` 3/8)
**Metrics:** **498 → 514 production lines** (2026-12-20; counted to the first `#[cfg(test)]`) · budget 500 · **1.03× over**
**Thresholds breached:** length 514 > 500
**Restructure:** `extract_module --to_file` — `/code-restructuring` territory
**Status:** Open — unclaimed; decomposition deferred to the post-stack sweep (see below)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-20 | 498 → 514 | First recorded by #1275's wrap gate. The file was under budget at the merge-base (498); this PR's two `dismiss_session_start` impls pushed it past 500. Every `#start-tab` node wires its RPC through this file, so a split here would cascade conflicts through the stack; deferred to a follow-up branch after the stack lands |

## What would close it

Extract a cohesive seam (e.g. one service's port impls) into a sibling module with
`tddy-tools restructure`, once no `#start-tab` node still has the file in flight, and bring
the remainder under 500 production lines.
