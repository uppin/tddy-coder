# oversized-file: session_coordinate_handlers.rs

**Location:** `packages/tddy-agent-launch/src/session_coordinate_handlers.rs`
**Category:** oversized-file
**Detected:** 2026-12-20 — `/pr-wrap` step 3.5 on PR #1268 (`#start-tab` 1/8)
**Metrics:** **511 production lines** (2026-12-20; counted to the first `#[cfg(test)]`) · budget 500 · **1.02× over**
**Thresholds breached:** length 511 > 500
**Restructure:** `extract_module --to_file` — `/code-restructuring` territory
**Status:** Open — regressed 2026-12-21; unclaimed; decomposition deferred to the post-stack sweep (see Measurement history)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-20 | 512 → 511 | First recorded by #1268's wrap gate. The file was already over budget at the merge-base (512); this PR shrank it by one line (5 added, 6 removed at the streamed-start spawn) and did not grow it. Every other `#start-tab` node (n3 #1275, n4 #1277, n5 #1279, n6 #1283, n7 #1280, n8 #1281) touches this file, so a split here would cascade conflicts through the stack; deferred to a follow-up branch after the stack lands |
| 2026-12-20 | 511 → 523 | **Worse** by 12 in #1275 (`#start-tab` 3/8): `list_sessions_at_session_coordinate` answers local starts and `watch_sessions` passes `include_starts`. Still open, unclaimed; the same post-stack sweep owns the split |
| 2026-12-21 | 523 → 530 | **Worse** by 7 in #1283 (`#start-tab` 6/8): `list_sessions_at_session_coordinate` passes `include_starts` to the peer ask and merges peers' starts beside this host's own. Still open, unclaimed; the same post-stack sweep owns the split |
| 2026-12-26 | 531 → 540 | **worse** by 9: `#flat-deps` 7/15 (#1377) passes the git program in (`git: &GitProgram` or a resolver; signature growth, no concern moved in). Not split: [2026-12-25-git-program-threading-grew-oversized-files.md](../../../../docs/dev/todo/2026-12-25-git-program-threading-grew-oversized-files.md) |
| 2026-12-26 | 555 | **worse** by 15 (540 → 555): touched by `#flat-deps` 9/15 (#1379) (arguments of calls that now take the `Fs` port). Still over budget |
| 2026-12-26 | 557 | **worse** by 2 (555 → 557): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 539 | **better** by 18 (557 → 539): `#flat-deps` 14/15 (#1384) passes the `Fs` port here (+6) and moves the two wire mappers to `session_entry_wire.rs`. Still over budget |
| 2026-12-26 | 541 | **worse** by 2 (539 → 541): `#flat-deps` 15/15 (#1385), signature growth from passing the `Fs` port. Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 541 → 544 | **worse** by 3: #1481 (`#flat-ports` 10/16) — the handlers hold the injected `UserDirs` port beside the config dir (field + constructor parameter + the `sessions_base_for_user` call replacing the kernel free function). Not split: stacked #1488 (kernel-peers) shares the file; deferred to the stack sweep |
| 2026-12-30 | 541 → 546 | **worse** by 5 (#flat-t4 65): two calls pass the `UserDirs` port and the reflowed activity feed. Split deferred: signature growth, no concern moved in |

## What would close it

Extract a cohesive seam (e.g. the session-coordinate handlers' start/stop wiring) into a sibling
module with `tddy-tools restructure`, once no `#start-tab` node still has the file in flight, and
bring the remainder under 500 production lines.
