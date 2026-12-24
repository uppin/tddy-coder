# oversized-file: diffs/apply.rs

**Location:** `packages/tddy-git-stub/src/diffs/apply.rs`
**Category:** oversized-file
**Detected:** 2026-12-24 — `/pr-wrap` step 3.5 file-length gate on PR #1325 (`feature/bazel-rust-2/git-stub-merge`), production lines counted to the first `#[cfg(test)]`
**Metrics:** **1122 production lines** · budget 500 · **2.24× over**
**Thresholds breached:** length 1122 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**; shared with parent PR #1323 (`git-stub-diff`), deferred per stack-branch rule (`docs/dev/todo/2026-12-24-tddy-git-stub-oversized-modules.md`)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-24 | 1110 → 1122 | #1325 (`#bazel-rust-2` 16/19): named conflict-marker labels for merge/rebase + fix for pure-insertion span filtering in `side_content`. Deferred because parent PR #1323 owns the file in the `git-seam` stack |

## What would close it — candidate seams (not proven)

Split 3-way merge (`merge3`, `side_content`) and patch parsing/application into separate submodules via `tddy-tools restructure` once the `git-seam` stack lands.
