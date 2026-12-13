# PRD: Web-only CI classification must see the whole stack (#snapshot-only 2/3)

**Date**: 2026-12-13
**Type**: Bug Fix
**Streak:** `#snapshot-only` — n3 of 3 (standalone, renumbered label 2/3)

## Summary

A web-only PR stacked on an unmerged Rust-changing PR currently classifies as `web-only` because
the build gate diffs only the PR's own base. Its web shards then run against master snapshot
binaries that lack the parent PR's Rust changes. Classification must use the cumulative diff from
the merge-base with `master` to the head, so any Rust in the stack forces `full`.

## Operator decision (2026-12-13)

- Q11 = A: classify on the cumulative `master...head` diff; fail-closed, no parent-artifact staging.

## Acceptance criteria

- [ ] A stacked web-only PR whose ancestor touches Rust classifies `full`.
- [ ] A stacked web-only PR whose whole stack is web-only still classifies `web-only`.
- [ ] An ordinary PR against `master` classifies exactly as before.
