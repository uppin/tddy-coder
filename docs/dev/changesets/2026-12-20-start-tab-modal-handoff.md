# 2026-12-20 — The new-session modal hands a start off to its Progress tab (#start-tab 7/8)

**Type:** Feature · **Packages:** `tddy-session-create-web`, `tddy-session-web`, `tddy-storybook`
**PR:** [#1291](https://github.com/uppin/tddy-coder/pull/1291) (replaces
[#1280](https://github.com/uppin/tddy-coder/pull/1280), auto-closed during a rebase cascade)

The modal streams its start; on `started` the screen's hand-off store takes the stream (and the
request, label and follow-up), the start row is added, the modal closes and the Progress tab
opens. The store drains the stream to its end, runs the Shell follow-up on success, and keeps
the outcome so the Progress tab can offer the branch-conflict choices and the missing-tmux
retry, each a new handed-off start. Detail:
[packages/tddy-session-create-web/docs/changesets/2026-12-20-start-tab-modal-handoff.md](../../../packages/tddy-session-create-web/docs/changesets/2026-12-20-start-tab-modal-handoff.md),
[packages/tddy-session-web/docs/changesets/2026-12-20-start-tab-modal-handoff.md](../../../packages/tddy-session-web/docs/changesets/2026-12-20-start-tab-modal-handoff.md);
behaviour: [docs/ft/web/create-session-package.md](../../ft/web/create-session-package.md)
§ New session modal.

Validation at wrap ([W], 2026-12-22): rebased single-mode onto the base tip
`469752e57` (`feature/start-tab/peer-starts`, #1283) — clean, six commits, leak check passed
(`origin/feature/start-tab/peer-starts..HEAD` is this PR's commits only) — and pushed with
lease. The diff contains only this PR's files; parent symbols (`addOptimisticStart`,
`sessionsDrawerPathForStart`, `SessionStartView.failureActions`) are consumed, not implemented;
no `TODO(modal-handoff)` stub, added `TODO`/`FIXME`, or console output remains. CI on the
pre-rebase head `13a246117` is green (Rust 16117/16117, web shards pass, MERGEABLE CLEAN); no
local cargo was run (web node — CI verifies). Snapshot mode: the changeset planned
`frontend-only`, the worktree is full (off) and the diff touches no Rust, so no snapshot build
was needed; the mismatch is recorded here rather than silently readied over. The base stays
`feature/start-tab/peer-starts` — repointing to `master` is refused inside a registered stack
and landing owns it.

Backlog: no `docs/dev/todo/` entry is deleted by this wrap. The changeset's prerequisites stay
open with new measurements and a keep recommendation each:
`2026-12-10-new-session-modal-over-500-lines.md` (⚠ DURING, `NewSessionModal.tsx` 502 → 520)
and the drawer-screen entry behind
`packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md`
(620 → 643). Recommendation: keep both for the post-stack sweep — the dependent node
(#1281) touches both files, so a split here would cascade into its diff.

Code issues: `oversized-file-sessions-drawer-screen.md` is re-measured 620 → 643 and stays
open for the sweep, with a new measurement row. The file-length gate over the PR range
measured, in production lines: `NewSessionModal.tsx` 502 → 520 and `SessionsDrawerScreen.tsx`
620 → 643 (both already over budget, grown by this PR's wiring — both stack-shared with
#1281, recorded above instead of split); every other touched non-test file stays under 500.
No record in the touched packages is claimed by #1291, and no other open record there was
affected. One info finding: a retry refused before its task rejects into a `void` promise in
`HandedOffStartActions` with no visible reason — left as-is, since the tab's error surface for
a refused retry is n8's neighbouring work to settle consistently.
