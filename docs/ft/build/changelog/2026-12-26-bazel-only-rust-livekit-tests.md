# 2026-12-26 — The LiveKit suites run under Bazel against one shared server

**Type:** Feature (build infrastructure)
**PR:** [#1410](https://github.com/uppin/tddy-coder/pull/1410) · **Branch:** `feature/bazel-only-rust/livekit-tests`

- **All 37 test files that need a LiveKit server are `livekit` Bazel targets**: the 25 suites of
  `tddy-livekit-compat-tests`, the testkit's integration suite, the daemon's seven,
  `tddy-session-lifecycle`'s two and `tddy-worktree-service`'s two. No file is excluded from Bazel.
- **`scripts/bazel-livekit.sh [<label>…]`** starts one pinned server or reuses
  `LIVEKIT_TESTKIT_WS_URL`, runs the set through `bazel test --config=livekit`, and stops what it
  started — a failed run included, its status kept. A run without a server fails the tests loudly
  instead of starting 37 containers.
- **`--config=livekit`** forwards the server variable and runs four suites at a time
  (`--local_test_jobs=4`, `--test-threads=1`); `livekit` is a capability of
  `scripts/bazel-capabilities.sh` (`docker`, `curl`).
- **CI's `Rust LiveKit e2e tests`** runs the script on ubuntu-24.04 through the Bazel check's recipe
  (the `.github/actions/bazel-setup` action), publishes one JUnit case per Rust test, and starts no
  nix shell. The cargo legs run no LiveKit suite: the filtersets moved the set once, and a script
  test pins that the LiveKit filterset selects exactly those 37 suites.
- **The `kill_livekit_after_seconds` drill is gone** with the e2e server steps it drove, and
  `scripts/livekit-ci-server.sh stop-after` with its last user.
- **Docs:** [`docs/ft/build/bazel.md`](../bazel.md),
  [`docs/dev/guides/bazel.md`](../../../dev/guides/bazel.md),
  [`docs/dev/guides/ci.md`](../../../dev/guides/ci.md), and lesson 88 in
  `.agents/skills/migration-to-bazel/SKILL.md`.
