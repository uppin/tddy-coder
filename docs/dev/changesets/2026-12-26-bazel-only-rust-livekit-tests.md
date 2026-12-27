# 2026-12-26 — The LiveKit suites run under Bazel against one shared server (`#bazel-only-rust` 13/16)

**Type:** Architecture Change
**PR:** [#1410](https://github.com/uppin/tddy-coder/pull/1410) · **Branch:** `feature/bazel-only-rust/livekit-tests`
**Snapshot mode:** full

## Summary

All 37 test files that need a LiveKit server are `livekit` Bazel targets now, run by
`scripts/bazel-livekit.sh [<label>…]`: it starts one pinned server (`scripts/livekit-ci-server.sh`)
or reuses `LIVEKIT_TESTKIT_WS_URL`, runs the set through `bazel test --config=livekit`, and stops
what it started — a failed run included, its status kept. CI's `Rust LiveKit e2e tests` runs the
same script on ubuntu-24.04 through the Bazel check's recipe; the cargo legs no longer run any
LiveKit suite. A `bazel test --config=livekit` run without a server fails the tests loudly instead
of starting 37 containers.

## Technical changes

- **`--config=livekit`** in `.bazelrc` forwards `LIVEKIT_TESTKIT_WS_URL`, filters to the `livekit`
  tag, and keeps nextest's width (`--local_test_jobs=4`, `--test-threads=1`). `livekit` joins the
  known capabilities of `scripts/bazel-capabilities.sh` (`docker`, `curl`).
- **37 targets across five crates**: the 25 suites of `tddy-livekit-compat-tests`, the testkit's
  integration suite, the daemon's seven, `tddy-session-lifecycle`'s two (one in
  `whole/tools-cli-tests`), and `tddy-worktree-service`'s two. The crates stage the binaries the
  suites spawn (`tddy-coder`, `tddy-remote-git-repo`) and name the toolchain directory the daemon
  suites need. No file is `excluded_tests` any more; five `2026-12-22-bazel-tests-*` TODO files are
  deleted, the `tddy-session-lifecycle` one keeps its host-tools half.
- **The filtersets moved the set once**: `.config/rust-e2e.filterset` loses the ten
  daemon/session/worktree binaries; `.config/rust-livekit-e2e.filterset` gains them. The unit legs
  run the complement of both, so every suite runs in exactly one place — pinned by a script test
  that evaluates the LiveKit filterset against the real workspace and requires exactly the 37.
  The package terms carry `not binary(…)` exclusions for the two packages' serverless guard suites,
  and every `binary()` term whose name exists in two packages is package-qualified.
- **The `kill_livekit_after_seconds` drill is gone** with the e2e server steps it drove;
  `scripts/livekit-ci-server.sh stop-after` had no user left and is removed with its tests.
- **A failed server stop speaks**: `scripts/bazel-livekit.sh` reports it, still removes its
  temporary file, and exits with Bazel's status.
- **The three tests nextest permanently skipped are covered, none carried as a Bazel skip**: the
  testkit's two lib unit tests already ran hermetically in `tddy-livekit-testkit-unit`;
  `real_git_interop`'s throughput probe stays `#[ignore]`d, runnable with `--test_arg=--ignored`.

Guide: [bazel.md § Non-hermetic tests](../guides/bazel.md#non-hermetic-tests). Feature docs:
[build/bazel.md](../../ft/build/bazel.md), [ci.md § The shared LiveKit server](../guides/ci.md#the-shared-livekit-server).
Lesson 88 in `.agents/skills/migration-to-bazel/SKILL.md`.

## Backlog entries closed

- *Bazel left the LiveKit suites out* (`2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`,
  `-tddy-livekit-testkit.md`, `-tddy-daemon.md`, `-tddy-worktree-service.md`): all 37 files run.
- *The e2e leg's shared LiveKit server* (the LiveKit half of
  `2026-10-04-rust-e2e-leg-shared-livekit-and-deadline-waits.md`): the leg runs no LiveKit suite
  any more; the drill item closed by removal. Deadline waits stay open.

## Not proven when this was written

The rewritten `Rust LiveKit e2e tests` job's own behaviour on a runner (docker, the Bazel cache
restore, the JUnit publish), arm64, and macOS.
