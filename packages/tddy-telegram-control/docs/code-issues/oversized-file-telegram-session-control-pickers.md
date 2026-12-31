# oversized-file: pickers.rs — the picker chain and the workflow spawn

**Location:** `packages/tddy-telegram-control/src/telegram_session_control/pickers.rs`
**Category:** oversized-file
**Detected:** 2026-09-22 by the `/pr-wrap` file-length gate and `/analyze-clean-code` on #494 (`#carve` 8/11)
**Metrics:** **705 production lines** (no `#[cfg(test)]` module) · budget 500 · **+205**, measured to the first `#[cfg(test)]`
**Thresholds breached:** length 705 > 500
**Restructure:** required — see *What would close it*
**Status:** Open — regressed 2026-11-06 (617 → 627 in #824, `#agent-tools` 18/19; split deferred to the sweep node n20 by the developer); narrowed 2026-10-22 (706 → 617, `spawn_telegram_workflow` moved to `workflow_launch.rs`); regressed 2026-10-08 (705 → 706 in #516, `#keyring` 9/9) — **unclaimed**; produced by a move-only split, deferral consented by the developer (`docs/dev/todo/2026-09-22-telegram-control-plane-left-over-budget-by-a-move-only-node.md`)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-22 | 705 | first detection — created by #494's split of `telegram_session_control.rs` |
| 2026-10-08 | 706 | 705 on `origin/master` → 706 after `#keyring` 9/9 (#516); split deferred with the developer's consent — see the backlog entry "`#keyring` 9/9 left files over the 500-production-line budget" (2026-10-08): +1 line |
| 2026-10-22 | 617 | `2026-10-22-telegram-satellite`: **−89**. `spawn_telegram_workflow` left for `telegram_session_control/workflow_launch.rs` (in-crate, split in four, to close its CRAP finding). Narrowed; still over 500 |
| 2026-11-06 | 627 | `#agent-tools 18/19` (`telegram-spec-launch`): **+10** (617 → 627). The claude-only conflict pre-check and the per-agent model keyboards are gone (and with them the claude/cursor derivations); the agent keyboard, the generic model keyboard and `pending_session_agent` came in. Not split here — the sweep node (n20) owns the split. |
| 2026-11-20 | 627 → 628 | **Regressed by 1** in #958 (`#session-liveness` 1/4): the branch-owner scan reads the held live set (`let live = …`). Not split: the file is stack-shared with n2–n4 of that stack |
| 2026-12-25 | 634 | **worse** by 6 (628 → 634): `#flat-deps` 2/15 (#1372) threads `git: &GitProgram` through it (signature growth); split deferred, see the PR |
| 2026-12-26 | 634 → 648 | **worse** by 14: `#flat-deps` 7/15 (#1377) passes the git program in (`git: &GitProgram` or a resolver; signature growth, no concern moved in). Not split: [2026-12-25-git-program-threading-grew-oversized-files.md](../../../../docs/dev/todo/2026-12-25-git-program-threading-grew-oversized-files.md) |
| 2026-12-26 | 651 | **worse** by 3 (648 → 651): `#flat-deps` 9/15 (#1379), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 634 | **better** by 17 (651 → 634): `#flat-deps` 10/15 (#1380) moves the two registry ref lookups to `project_refs.rs`, where they pass the `Fs` port |
| 2026-12-26 | 635 | **worse** by 1 (634 → 635): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 638 | **worse** by 3 (635 → 638): `#flat-deps` 14/15 (#1384), signature growth from passing the `Fs` port. Split deferred: under the 5-line bound this streak restores |
| 2026-12-30 | 659 | **unchanged by** `#flat-t4` 55 (#1618), which edits three expressions and adds no line; 659 is what `wc -l` counts on its base |

## What the tool found

**705 production lines**, no test module. The keyboard picker chain — intent → project → branch
(and branch-more) → conflict → model → agent — plus `spawn_telegram_workflow` (`:618`), the
Telegram-started spawn path, which calls
`merge_chain_integration_base_with_explicit_operator_overrides` (`:658`) and the presenter
observer. `handle_telegram_branch_callback` (`:220`) is **177 lines** on its own and has its own
record, `complexity-telegram-session-control-handle-telegram-branch-callback.md`.

## Why it matters here

Every Telegram session start walks this chain, so it is the module most operator-facing changes
touch; the one long handler makes each such change a read of 177 lines.

`#carve` 8/11 (#494) split the unsplit 3,980-line `telegram_session_control.rs` into seven
modules by line range, as a **move-only** step: the node's boundary forbade decomposing any
handler, and the split was pinned against an 800-line ceiling (AC5), not the repo's 500. So every
module is a faithful slice of the old file, and five of them landed over budget.

## What would close it

Two moves, one move-only and one not:

- **Move-only:** `spawn_telegram_workflow` next to the rest of the spawn helpers in
  `workflow_spawn.rs` (375 lines, room for it), which takes this file to about 620 and `workflow_spawn.rs` to about 460.
- **Decomposition:** `handle_telegram_branch_callback` by `extract_method` along its branch
  structure — the fix its own complexity record describes. With that, the file goes under 500.

## Verified by hand

2026-09-22: counted production lines to the first `#[cfg(test)]` and confirmed it opens the
file's test module rather than a `#[cfg(test)] use`. Seam notes are from `/analyze-clean-code` on
#494 and were checked against the item list of the file.
