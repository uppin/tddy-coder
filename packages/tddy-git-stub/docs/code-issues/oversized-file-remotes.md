# oversized-file: remotes.rs

**Location:** `packages/tddy-git-stub/src/remotes.rs`
**Category:** oversized-file
**Detected:** 2026-12-24 — `/pr-wrap` step 3.5 file-length gate on PR #1325 (`feature/bazel-rust-2/git-stub-merge`), production lines counted to the first `#[cfg(test)]`
**Metrics:** **1234 production lines** · budget 500 · **2.47× over**
**Thresholds breached:** length 1234 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**; shared with parent PR #1321 (`git-stub-remotes`), deferred per stack-branch rule (`docs/dev/todo/2026-12-24-tddy-git-stub-oversized-modules.md`)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-24 | 1147 → 1234 | #1325 (`#bazel-rust-2` 16/19): `push --force-with-lease` support and `PushFlags`. Deferred because parent PR #1321 owns the file in the `git-seam` stack |

## What would close it — candidate seams (not proven)

Split `remote`, `fetch`, `push`, and `clone` handlers into submodules under `remotes/` via `tddy-tools restructure` once the `git-seam` stack lands.
