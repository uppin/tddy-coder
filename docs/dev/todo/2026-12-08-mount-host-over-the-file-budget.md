# 2026-12-08 — mount_host.rs is over the 500-production-line budget

**Category:** Oversized file
**Source:** `#live-truth` 1/5 ([PR #1180](https://github.com/uppin/tddy-coder/pull/1180)), `/pr-wrap` 3.5 file-length gate

`packages/tddy-daemon/src/runtime/mount_host.rs` reached **513 production lines** (493 before
#1180), over the 500 budget. #1180 added the `record_agent_runs` wiring method beside
`forward_agent_ends` — the plan places the daemon's wiring there, with no split planned for it.

The file is the daemon's mount-stage wiring; a split would follow the existing per-stage submodule
pattern (`open_shared.rs` and friends): group the session-notification and run-record forwarders into
a sibling module. Deferred by the operator's standing rule for this stack: no restructuring or file
splits beyond what the plan says; the deferral is recorded instead. Revisit at the next bounds sweep.
