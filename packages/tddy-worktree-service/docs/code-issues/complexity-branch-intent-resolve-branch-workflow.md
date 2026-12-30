# complexity: resolve_branch_workflow

**Location:** `packages/tddy-worktree-service/api/branch_intent.rs:106` — `resolve_branch_workflow`
**Moved:** 2026-12-30 (#1588), from `src/branch_intent.rs` into the crate's interface
**Category:** complexity
**Detected:** 2026-09-18 — targeted by `/jev-restructuring` sweep, measured by structural scan
**Metrics:** **86 lines** · **nesting depth 5** · 4 parameters · 6 branch/match lines · 3 early exits
**Thresholds breached:** length 86 > 60; nesting 5 > 4 (`/analyze-clean-code`)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — **unclaimed**
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Lines | Nesting | Branches | Early exits | Note |
|---|---|---|---|---|---|
| 2026-09-18 | 86 | 5 | 6 | 3 | first detection |
| 2026-10-22 | 86 | — | — | — | touched by `#provider-route` 3/9 (#664) and **unchanged by it**: the file gained an opencode-cli policy beside the other policies (now `BranchIntentPolicy::cli_harness(session_type)`); `resolve_branch_workflow` is 86 lines (fn line to closing brace) on the base and on HEAD |
| 2026-10-22 | 86 | — | — | — | touched by `#provider-route` 6/9 (#667) and **unchanged by it**: the opencode-cli policy became `BranchIntentPolicy::cli_harness(session_type)` (generated branch prefix = the harness's session type, so `muse-cli` shares it); `resolve_branch_workflow` is 86 lines (fn line to closing brace) on `origin/feature/provider-route/default-route` and on HEAD |
| 2026-11-06 | 86 → 86 | 5 | — | — | **unchanged** in #823 (`#agent-tools` 17/19), which deleted `BranchIntentPolicy::{claude_cli, cursor_cli, cli_harness}` above it (the function moved from line 134 to 106); fn line to closing brace on `origin/feature/agent-tools/spec-backend` (`d325fba73`) and HEAD |
| 2026-12-04 | 86 → 86 | — | — | — | **unchanged** in #1106 (n34), which touched its module: a `workspace` start with `repo_path` or `home_directory` skips branch-intent resolution entirely (the adoptive placements never reach `resolve_branch_workflow`), and the cut arms resolve as before. No third mode added — the ⚠ DURING constraint in the changeset. No coverage run (the worktree's `target/` was deleted on the disk budget; a re-measure needs a cold rebuild) |
| 2026-12-30 | 86 → 86 | — | — | — | **moved, unchanged** in #1588: the module is now `api/branch_intent.rs`; only its `tddy_changeset_format` import differs |

## What the tool found

The body is **86 lines**, 1.4x the 60-line ceiling at which `/analyze-clean-code` says a function must be refactored.

The function carries **6 branch or match lines** and **3 early exits**
(`return` / `?`). Its file is 352 lines total, 196 of them production, across 0 functions.

**How this was found.** `/jev-restructuring` ranked it 40 of 3,503 production units by
semantic shape (Jev classified it `tangled_dispatch`). That ranking is **targeting only** and appears
in no metric above — every number in this record comes from a structural scan and can be re-derived
without an API call.

## Why it matters here

Within its file this is the body a change to this area has to be read in full to modify safely.


## What would close it

Bring it under the `/analyze-clean-code` thresholds — length 86 > 60; nesting 5 > 4 — by `extract_method`
along the branch structure. Anchor with `tddy-tools restructure anchors`, never by hand, then prove
the seam with `restructure check --deep` against a warm index (`./run-index-daemon`).

⚠ **Re-measure before acting.** This record was generated in a batch of 100 from one sweep. Confirm
the numbers still hold and that the finding is real before spending a PR on it — an unverified
finding is a lead, not an issue.
