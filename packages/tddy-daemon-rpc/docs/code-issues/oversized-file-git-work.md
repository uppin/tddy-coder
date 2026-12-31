# oversized-file: git_work.rs

**Location:** `packages/tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1380 (`#flat-deps` 10/15)
**Metrics:** **567 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 567 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 525 | first record; 524 before #1380, +1 (the filesystem port) |
| 2026-12-30 | 562 | **worse** by 8 (554 → 562): #1611 (`#flat-t4` 39), the git resolver field and parameters. Split deferred, see `docs/dev/todo/2026-12-30-git-resolver-injection-grew-oversized-files.md` |
| 2026-12-31 | 567 | **worse** by 5: #1634 (`#flat-t4` 72b), the injected engine field |
| 2026-12-31 | 567 → 568 | **worse** by 1 in #1635 (`#flat-t4` 23b): an api path grew by a line. Split not done: the node adds only injection |

## What the tool found

The module holds the git work of the work-item tools.

## What would close it

A measured count at or below 500, by extracting one concern into a submodule.
