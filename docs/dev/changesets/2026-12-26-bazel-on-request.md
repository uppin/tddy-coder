# 2026-12-26 — Bazel runs on a pull request only on a `#forcebazel` comment

**Problem.** Every ready pull request ran the whole cargo CI and, beside it, the `Bazel` check: a selection job, four
shards and a release build. With several sessions pushing at once the runners were taken for hours, and required
checks waited behind a check that is not required.

**Change** (operator decision, 2026-12-26).

- **`bazel.yml`** has no `pull_request` trigger any more. `master` pushes and manual dispatches are as before.
- **`forcebazel.yml`** is new: a `#forcebazel` comment from someone with write access dispatches `bazel.yml` on the
  pull request's head branch, once. The run builds every target, and its checks show on the pull request. A second
  comment replaces the run in flight; a later push needs a new comment.
- **`forcebuild.yml`** no longer dispatches Bazel, or `#forcebuild` on a draft would have brought it back.

**Kept:** `scripts/bazel-affected.ts` can still pick only the targets a pull request reaches, and `bazel.yml` keeps
that half of its selection step. Nothing uses it until Bazel runs on every pull request again.

**What this gives up:** a pull request that breaks the Bazel build shows it only on `master`, unless someone asked for
the run.

Guide: [ci.md § Bazel check](../guides/ci.md#bazel-check).
