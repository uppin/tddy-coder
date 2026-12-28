# 2026-12-28 — The check `E2E rig build` builds the e2e rigs

**Type:** CI

- **Now** the check `E2E rig build` (`.github/workflows/release-e2e.yml`, beside `Release build`, neither waits) builds the e2e rigs of packages/tddy-e2e/{coder,livekit,screen} with `-c opt` (`scripts/bazel-e2e.sh`): on every push to `master`, and on a pull request when the change reaches a rig or the program they start (`scripts/release-scope.ts`, `e2eScope`).
- Most rigs start the shipped `tddy-coder` from outside and link none of its code. They are built without their runfiles, which hold the program; that stays with `Release build`. The other rigs are built whole.
- The rigs job keeps a cache of its own (`bazel-changed-v2-…-rigs-…`), the same way the release build does.
- `ci.yml` runs `scripts/bazel-e2e.test.ts` with the other script tests.
- Each release run also drops the cache entries its own supersede, and those of deleted branches (`scripts/bazel-cache.ts results-retention`). Before, only `bazel.yml` cleaned up, and never after a deleted branch.
