# 2026-12-05 — split host_roster_wiring

**Category:** Refactor
**Source:** host-roster-task-tools changeset (#1124), 2026-12-05

- **Split `RosterHostIdsOverRoster` out of `packages/tddy-daemon/src/host_roster_wiring.rs`** — #1124 grew the file from 457 to 529 production lines, past the 500-line budget. The seam is the `RosterHostIdsOverRoster` struct, its constructor and its `RosterHostIds` impl (all added by #1124), moved into a sibling module of the same crate with the one caller in `packages/tddy-daemon/src/runtime/mount.rs` re-pointed. Deferred by operator decision (2026-12-05) so #1124 could go to CI; do it with the restructure engine only (`code-restructuring` skill, `move_item` with `reexport: "none"`), never by hand.
