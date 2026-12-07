# complexity: stream_execute_tool

**Location:** `packages/tddy-daemon-rpc/src/exec_tool/ports.rs:99` — `stream_execute_tool` (now on `ExecToolRpcHandler`)
**Moved:** 2026-09-23 by #520 (#carve 11) — from `packages/tddy-session-lifecycle/src/connection_service/svc_exec_tool_ports.rs:84`; body unchanged except `self.x` → the handler's fields and components, which rustfmt re-wraps (73 → 82 lines)
**Category:** complexity
**Detected:** 2026-09-18 — targeted by `/jev-restructuring` sweep, measured by structural scan
**Metrics:** **73 lines** · **nesting depth 5** · 1 parameters · 6 branch/match lines · 8 early exits
**Thresholds breached:** length 73 > 60; nesting 5 > 4 (`/analyze-clean-code`)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — regressed 2026-10-25 (80 → 86 lines, nesting +1, by `#start-parity` 1/9, #750) — **unclaimed**
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Lines | Nesting | Branches | Early exits | Note |
|---|---|---|---|---|---|
| 2026-09-18 | 73 | 5 | 6 | 8 | first detection |
| 2026-09-23 | 82 | 5 | 6 | 8 | moved to `tddy-daemon-rpc`; length from re-wrapped field paths, not new logic |
| 2026-09-23 | 82 | 5 | 6 | 8 | re-measured at the #520 wrap: unchanged since the move; still at `exec_tool/ports.rs:99`, nesting and early exits identical to the lifecycle original |
| 2026-10-23 | 81 | 4 | — | — | touched by #699 (`#project-home` 4/7), **unchanged in length**: the project-home read-only refusal joined the path-traversal check in one call (`role_guard::reject_refused_local_exec_tool`), so the call site stayed one line. Measured by the brace-depth structural scan (fn span 81 lines, body nesting 4 — this scan counts depth from the fn body, one less than the 2026-09-18 tool) |
| 2026-10-23 | 80 | 4 | — | — | touched by #700 (`#project-home` 5/7): the local call became `self.run_locally(..).await?` (the project-home tools are answered there), one line shorter. 81 → 80 by structural scan, fn line to closing brace on `origin/feature/project-home/home-session` (08cfc2a28) and HEAD; no coverage run |
| 2026-10-24 | 80 | — | — | — | **Not touched** by `fix-main-agent-harness-se-e79c8de0` (`c1df8e142..4348f160a`): 80 at both, fn line to closing brace (`exec_tool/ports.rs:100`). `/analyze-code-issues` re-run on `tddy-daemon-rpc` (287 tests across 85 files, join 66.8%): entered, CRAP < 6 |
| 2026-10-25 | 86 | 5 | — | — | **Regressed** by `#start-parity` 1/9 (#750): the local arm became a `match` on `serve_project_home_for_caller_held_elsewhere` (a caller another host holds), one level deeper. fn line to closing brace (`exec_tool/ports.rs:112`–`197`), structural scan. Fix deferred by developer instruction for this stack |
| 2026-11-28 | 87 | — | — | — | **Unchanged** — file `exec_tool/ports.rs` touched by #1064 (agent-token renewal), but only `execute_tool` grew (the reserved-name intercept, 4 lines); this function's body untouched, 87-line span at base and head |
| 2026-12-06 | 90 | — | — | — | **Grew by 3** — #1160 (`#app-debug` n1) added the pre-forward app-debug peer-addressed refusal (operator decision: a streamed call addressed at a peer is refused here, not answered by the peer's own gate). The added lines are one early-exit guard, no nesting change. The split stays deferred (operator 2026-12-06, no restructuring in this node), recorded in `docs/dev/todo/2026-12-06-app-debug-deferred-oversized-file-splits.md` |

## What the tool found

The body reaches **nesting depth 5**, 1.2x the depth at which `/analyze-clean-code` says a function must be refactored. Depth, not length, is the dominant defect here: at depth 5 a reader tracking one branch is holding 4 enclosing conditions that the indentation alone no longer makes visible.

The function carries **6 branch or match lines** and **8 early exits**
(`return` / `?`). Its file is 326 lines total, 326 of them production, with **no `#[cfg(test)]` block**, across 4 functions.

**How this was found.** `/jev-restructuring` ranked it 49 of 3,503 production units by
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
