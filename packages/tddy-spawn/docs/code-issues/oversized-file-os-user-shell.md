# oversized-file: os_user_shell.rs

**Location:** `packages/tddy-spawn/src/os_user_shell.rs`
**Category:** oversized-file
**Detected:** 2026-12-28 by the `/pr-wrap` step 3.5 file-length gate on #1481 (`#flat-ports` 10/16),
production lines counted to the first `#[cfg(test)]`
**Metrics:** **554 production lines** · budget 500 · 1.11× over
**Thresholds breached:** length 554 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-28 | 554 | first record. The file moved to `tddy-spawn` already over budget with the run-as-user machinery this PR returned to its owner (#1481, `#flat-ports` 10/16); this PR touched it (use-path lines only) and did not grow it. Not split here: stacked #1488 (kernel-peers) shares the file; deferred to the stack sweep |
| 2026-12-30 | 554 | unchanged by #1596 (`#flat-t4` 30): use-path and client-type lines only |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git
diff --name-status -M <merge-base>..HEAD`, lines before the first `#[cfg(test)]`).
The file was already at 554 lines before this PR.

## What would close it

A measured production-line count at or below 500, by extracting one concern (for example the
shell-candidate probing) into a submodule of `tddy-spawn`.
