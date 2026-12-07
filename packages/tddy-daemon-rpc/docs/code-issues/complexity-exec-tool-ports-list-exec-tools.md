# complexity: list_exec_tools

**Location:** `packages/tddy-daemon-rpc/src/exec_tool/ports.rs:182` — `list_exec_tools` (now on `ExecToolRpcHandler`)
**Moved:** 2026-09-23 by #520 (#carve 11) — from `packages/tddy-session-lifecycle/src/connection_service/svc_exec_tool_ports.rs:158`; body unchanged except `self.x` → the handler's fields and components, which rustfmt re-wraps (73 → 78 lines)
**Category:** complexity
**Detected:** 2026-09-18 — targeted by `/jev-restructuring` sweep, measured by structural scan
**Metrics:** **73 lines** · **nesting depth 5** · 1 parameters · 2 branch/match lines · 7 early exits
**Thresholds breached:** length 73 > 60; nesting 5 > 4 (`/analyze-clean-code`)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — **unclaimed**
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Lines | Nesting | Branches | Early exits | Note |
|---|---|---|---|---|---|
| 2026-09-18 | 73 | 5 | 2 | 7 | first detection |
| 2026-09-23 | 78 | 5 | 2 | 7 | moved to `tddy-daemon-rpc`; length from re-wrapped field paths, not new logic |
| 2026-09-23 | 78 | 5 | 2 | 7 | re-measured at the #520 wrap: unchanged since the move; still at `exec_tool/ports.rs:182`, nesting and early exits identical to the lifecycle original |
| 2026-09-24 | 78 | 5 | 2 | 7 | touched by #509 (`#keyring` 2/9) and **unchanged by it**: `let _os_user = self` → `&self` (the live `users:` holder), same line count, nesting and exits. Hand structural scan (fn line to closing brace; nesting by indentation; `return`/`?` count), identical method on the merge-base with `origin/master` (`4e7157d2`) and HEAD |
| 2026-10-23 | 72 | 6 | — | — | **better** by 6 in #700 (`#project-home` 5/7): the auth and the per-session catalog choice moved into `ExecToolRpcHandler::offered_catalog` (`exec_tool/project_home.rs`); the routing block (the depth) is untouched. 78 → 72 by structural scan, fn line to closing brace on `origin/feature/project-home/home-session` (08cfc2a28) and HEAD; no coverage run (this scan counts brace depth from the impl, 6) |
| 2026-10-24 | 72 | — | — | — | **Not touched** by `fix-main-agent-harness-se-e79c8de0` (`c1df8e142..4348f160a`): 72 at both, fn line to closing brace (`exec_tool/ports.rs:181`). `/analyze-code-issues` re-run on `tddy-daemon-rpc` (287 tests across 85 files, join 66.8%): entered, CRAP below the report's top-50 cut (< 6). The finding is length, not risk |
| 2026-11-22 | 72 | — | — | — | **Not touched** by #1006 (`#workqueue` 5/14), which rewrote work-tool listing by queue access: the change sits in `ExecToolRpcHandler::offered_catalog` (`exec_tool/project_home.rs`) behind one tool-engine helper (`with_work_tools_offered_to`), so `list_exec_tools` itself did not grow — the ⚠ DURING condition that changeset set |
| 2026-12-06 | 72 | — | — | — | **Unchanged** — touched by #1160 (`#app-debug` n1) but not grown: the app-debug family joined the offered set through `offered_catalog`'s widening step (`exec_tool/project_home.rs`, after `with_work_and_group_session_tools_offered_to`), the ⚠ DURING condition that changeset set — no branch added to `list_exec_tools` itself. fn line to closing brace (`exec_tool/ports.rs:152`–`223`), structural scan, at this PR's wrap |

## What the tool found

The body reaches **nesting depth 5**, 1.2x the depth at which `/analyze-clean-code` says a function must be refactored. Depth, not length, is the dominant defect here: at depth 5 a reader tracking one branch is holding 4 enclosing conditions that the indentation alone no longer makes visible.

The function carries **2 branch or match lines** and **7 early exits**
(`return` / `?`). Its file is 326 lines total, 326 of them production, with **no `#[cfg(test)]` block**, across 4 functions.

**How this was found.** `/jev-restructuring` ranked it 46 of 3,503 production units by
semantic shape (Jev classified it `tangled_dispatch`). That ranking is **targeting only** and appears
in no metric above — every number in this record comes from a structural scan and can be re-derived
without an API call.

## Why it matters here

Within its file this is the body a change to this area has to be read in full to modify safely.
With no unit test in the file, nothing catches a behaviour change made while restructuring it.

## What would close it

Bring it under the `/analyze-clean-code` thresholds — length 73 > 60; nesting 5 > 4 — by `extract_method`
along the branch structure. Anchor with `tddy-tools restructure anchors`, never by hand, then prove
the seam with `restructure check --deep` against a warm index (`./run-index-daemon`).

⚠ **Re-measure before acting.** This record was generated in a batch of 100 from one sweep. Confirm
the numbers still hold and that the finding is real before spending a PR on it — an unverified
finding is a lead, not an issue.
