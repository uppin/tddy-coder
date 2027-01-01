# oversized-file: remotes.rs

**Location:** `packages/tddy-git-stub/src/remotes.rs`
**Category:** oversized-file
**Detected:** 2026-12-24 — `/pr-wrap` step 3.5 file-length gate on PR #1325 (`feature/bazel-rust-2/git-stub-merge`), production lines counted to the first `#[cfg(test)]`
**Metrics:** **1203 production lines** · budget 500 · **2.41× over**
**Thresholds breached:** length 1203 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**; shared with parent PR #1321 (`git-stub-remotes`), deferred per stack-branch rule (`docs/dev/todo/2026-12-24-tddy-git-stub-oversized-modules.md`)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-24 | 1147 → 1234 | #1325 (`#bazel-rust-2` 16/19): `push --force-with-lease` support and `PushFlags`. Deferred because parent PR #1321 owns the file in the `git-seam` stack |
| 2027-01-01 | 1234 → 1203 | The copying of objects moved to `remotes/objects.rs`; fetch and clone read the refs first |

## What would close it — candidate seams (not proven)

Split `remote`, `fetch`, `push`, and `clone` handlers into submodules under `remotes/` via `tddy-tools restructure` once the `git-seam` stack lands.
