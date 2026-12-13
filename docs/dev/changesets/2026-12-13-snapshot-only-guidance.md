# 2026-12-13 — Snapshot-mode guidance for planning and implementation

**Type:** Feature

The planning and implementation commands learn the snapshot-only worktree mode (#snapshot-only
3/3, the guidance node over [2026-12-13-snapshot-only-mode.md](2026-12-13-snapshot-only-mode.md)):
changesets carry a `**Snapshot mode:** frontend-only|full` header next to `**Complexity**`, decided
with the CI web-only allowlist (`bun scripts/ci-web-only.ts` — every planned path a JS workspace
package or a web CI input means frontend-only is available; an unknown path or an empty diff fails
closed to `full`), and each node's `## Placement` says whether its worktree runs in snapshot mode.

The planner commands (`/plan-streak`, `/plan-red`, `/plan-ft-dev`) ask the question with the
allowlist. The implementer briefs (`/green`, `/yolo-streak`) switch the worktree on with
`./snapshot-mode on` and verify before coding — the recorded SHA (`./snapshot-mode status`),
`TDDY_WORKSPACE_BIN_DIR` from the per-host cache, and one Rust build refused with the approved
error. `./snapshot-mode on` exiting 2 — darwin with an empty local cache, or a stack ancestor whose
diff changes Rust on any platform — is an operator question, never automatic: approve
`./snapshot-mode build-local` or decline and stay in full mode. A node that turns out to need Rust
mid-node stops and asks; with approval the worktree runs `./snapshot-mode off`, the node's
changeset header is reclassified `full`, and the full checks re-run. The validators
(`/validate-changes`, `/pr-wrap`) state the node's mode and flag a frontend-only diff that touches
Rust paths; `/fix-pr` keeps the mode on unless Rust is approved. The `pr-stack` skill records the
stacked-ancestor rule for the build-local ask. `.claude/commands/` mirrors `.agents/commands/`
(the directories are linked in this repo), pinned by `scripts/snapshot-guidance.test.ts` — 19
text-level tests, one per mirror file plus the header, switch-on/verify and stacked-ancestor
assertions.

See [docs/dev/guides/ci.md § Snapshot-only worktree mode](../guides/ci.md#snapshot-only-worktree-mode).
