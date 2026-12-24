# oversized-file: diffs/diff.rs

**Location:** `packages/tddy-git-stub/src/diffs/diff.rs`
**Category:** oversized-file
**Detected:** 2026-12-24 — `/pr-wrap` step 3.5 file-length gate on PR #1325 (`feature/bazel-rust-2/git-stub-merge`), production lines counted to the first `#[cfg(test)]`
**Metrics:** **1406 production lines** · budget 500 · **2.81× over**
**Thresholds breached:** length 1406 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**; shared with parent PR #1323 (`git-stub-diff`), deferred per stack-branch rule (`docs/dev/todo/2026-12-24-tddy-git-stub-oversized-modules.md`)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-24 | 1088 → 1406 | #1325 (`#bazel-rust-2` 16/19): combined unmerged conflict diffs and `--diff-filter=U` support. Deferred because parent PR #1323 owns the file in the `git-seam` stack |

## What would close it — candidate seams (not proven)

Split combined-diff formatting, output modes, and diff collection into submodules via `tddy-tools restructure` once the `git-seam` stack lands.
