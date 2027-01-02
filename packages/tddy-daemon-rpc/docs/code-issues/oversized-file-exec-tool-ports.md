# oversized-file: `packages/tddy-daemon-rpc/src/exec_tool/ports.rs`

**Location:** `packages/tddy-daemon-rpc/src/exec_tool/ports.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 by `/pr-wrap` step 3.5 file-length gate on #1160 (`#app-debug` n1), production lines counted to the first `#[cfg(test)]`
**Metrics:** **508 production lines** at #1160's head — budget 500 · **1.02× over**
**Thresholds breached:** length 508 > 500 — the file sat at 499 (one line under budget) at the merge-base; this PR grew it by 9
**Restructure:** required — split the per-concern answer stages (auth, peer routing, hosted clones, worktree resolution, the family dispatch) into sibling modules under `exec_tool/ports/`, `/code-restructuring` territory
**Status:** Open — **unclaimed**; the growth this PR caused is deferred with the operator's consent (the operator's brief for this node: "NO restructuring or file splits: record deferrals instead"), recorded in `docs/dev/todo/2026-12-06-app-debug-deferred-oversized-file-splits.md`

The 9 lines this PR added are the app-debug seams: the pre-forward peer-addressed refusal in
`answer_execute_tool` (and the same guard in `stream_execute_tool`, an operator decision) and the
`.await` on the now-async `offered_catalog` call. The file also carries the two open complexity
records `complexity-exec-tool-ports-list-exec-tools.md` and
`complexity-exec-tool-ports-stream-execute-tool.md` — the latter was grown by this PR's
operator-approved guard; its record says so.

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-06, #1160 gate | 499 → 508 | #1160 (`#app-debug` n1): the app-debug pre-forward refusal guards (unary + streamed) and the offered-catalog `.await`; split deferred with the operator's consent |
| 2026-12-19, #1259 gate | 508 → 509 | #1259 (`#deaf-peer` 3/5): both ExecuteTool handlers read the forwarding daemon from the request metadata before `into_inner()` and pass it on (+1, planned ≤ 2); split still deferred under the operator's brief for this node ("defer with a record, minimal growth"). `stream_execute_tool` changed one line, no growth |
| 2026-12-26 | 509 → 514 | **worse** by 5: `#flat-deps` 7/15 (#1377) passes the git program in (`git: &GitProgram` or a resolver; signature growth, no concern moved in). Not split: [2026-12-25-git-program-threading-grew-oversized-files.md](../../../../docs/dev/todo/2026-12-25-git-program-threading-grew-oversized-files.md) |
| 2026-12-26 | 515 | **worse** by 1 (514 → 515): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 518 | **worse** by 3 (515 → 518): `#flat-deps` 14/15 (#1384), signature growth from passing the `Fs` port. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 519 | **worse** by 1 (518 → 519): `#flat-deps` 15/15 (#1385), signature growth from passing the `Fs` port. Split deferred: under the 5-line bound this streak restores |
| 2026-12-30 | 520 → 523 | **worse** by 3 (#flat-t4 65): the call passes `&OsUserDirs` (or the reflowed feed argument) to a signature that now takes the port. Split deferred: under the 5-line bound |
| 2026-12-30 | 523 | unchanged by #1611 (`#flat-t4` 39): one line changed, no growth |
| 2026-12-30 | 523 → 531 | **worse** by 8 (#flat-t4 49): the conversation worktree source is asked for, and its absence refused. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-conversation-worktree-injection-grew-oversized-files.md) |
| 2027-01-02 | 534 → 532 | **better** by 2 (#queue-truth 4/12, #1700): the dispatch of the relay's internal names and the item-state call's became one `is_peer_only_tool` call instead of a two-name condition. Split still deferred |
