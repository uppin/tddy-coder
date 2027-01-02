# oversized-file: main.rs

**Location:** `packages/tddy-tools-cli/src/main.rs`
**Category:** oversized-file
**Detected:** 2026-12-30 by the `/pr-wrap` step 3.5 file-length gate on #1592 (`#flat-t4` 27)
**Metrics:** **532 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 532 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-30 | 529 → 532 | first record; #1592 adds the action-runtime injection. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-flat-t4-actions-injection-grew-oversized-files.md) |
| 2026-12-30 | 532 → 537 | **worse** by 5 in #1605 (`#flat-t4` 37): the goal-schema port is passed to four subcommands. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-recipe-port-injection-grew-oversized-files.md) |
| 2027-01-02 | 540 → 555 | **worse** by 15 in #1714 (`#flat-t4` 69a): the two host ports are installed and the models adapters passed. Split deferred with the [todo entry](../../../../docs/dev/todo/2026-12-30-flat-t4-actions-injection-grew-oversized-files.md) |

## What would close it

A measured count at or below 500, by moving one concern into a submodule.
