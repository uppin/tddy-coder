# Changeset: Run the LiveKit suites under Bazel against one shared server

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 4 — five crates, a real server, a CI check to swap
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 13/16
**PR:** [#1410](https://github.com/uppin/tddy-coder/pull/1410)

## Initial Discovery

[2026-12-26-bazel-only-rust-livekit-tests-initial-discovery.md](./2026-12-26-bazel-only-rust-livekit-tests-initial-discovery.md)

## Affected Packages

- **tddy-livekit-compat-tests** (`packages/tddy-livekit-compat-tests`): 25 files run
- **tddy-daemon** (`packages/tddy-daemon`): 7 files run
- **tddy-livekit-testkit** (`packages/tddy-livekit-testkit`): 1 file runs
- **tddy-session-lifecycle** (`packages/tddy-session-lifecycle`): 2 files run
- **tddy-worktree-service** (`packages/tddy-worktree-service`): 2 files run

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-livekit-tests.md](../../ft/build/1-WIP/PRD-2026-12-26-bazel-only-rust-livekit-tests.md)
- [build/bazel.md](../../ft/build/bazel.md)

## Summary

All 37 files are `livekit` targets sharing the server `LIVEKIT_TESTKIT_WS_URL` names. A run without that variable fails at once instead of starting 37 containers.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. 37 test files need a LiveKit server and are left out of Bazel by an operator decision of 2026-12-23, made while cargo still ran them.

## Responsibility

This PR owns:

- the `livekit` capability: `--config=livekit`, its tag and its server environment
- `Rust LiveKit e2e tests` running on Bazel
- `scripts/bazel-livekit.sh`: start or reuse the server, run the set, stop what it started

## Boundaries

This PR does not touch:

- `scripts/livekit-ci-server.sh`'s own behaviour
- replacing LiveKit with an in-process double

## Placement

**Streak:** `#bazel-only-rust` — 13 of 16
**Unit:** stack `capability-tests` — position 2 of 2 (2/16 · **13/16**)
**Base:** `feature/bazel-only-rust/capability-tests`
**Snapshot mode:** full — the worktree builds Rust
**Why stacked:** capability-tests: `--capabilities livekit` is one more set.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| 2/16 capability-tests (#1399) | capability sets that run by tag, per-file tags | `--capabilities livekit` is one more set (behaviour) | change the runner or the macro |

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `scripts/bazel-livekit.sh [<label>…]`: usage, exit statuses; body to implement

## Green wave

**Wave:** 2 of 4
**Greenable independently:** no — it needs 2/16 capability-tests (#1399) to deliver capability sets that run by tag, per-file tags
**Concurrent with:** 11/16 dev-scripts (#1408), 12/16 snapshot-packages (#1409), 14/16 desktop-bundle (#1411)
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-livekit-compat-tests.md](../todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md)

All 25 files run. The TODO file is deleted.

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-livekit-testkit.md](../todo/2026-12-22-bazel-tests-tddy-livekit-testkit.md)

The file runs. The TODO file is deleted.

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-daemon.md](../todo/2026-12-22-bazel-tests-tddy-daemon.md)

All seven files run. The TODO file is deleted.

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-worktree-service.md](../todo/2026-12-22-bazel-tests-tddy-worktree-service.md)

The last two files run. The TODO file is deleted.

### ✅ RESOLVED HERE (the LiveKit half) — [2026-12-22-bazel-tests-tddy-session-lifecycle.md](../todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md)

Both files run; the LiveKit rows are gone from the TODO, which keeps its `host-tools` half.

### ⚠ DURING — [2026-10-04-rust-e2e-leg-shared-livekit-and-deadline-waits.md](../todo/2026-10-04-rust-e2e-leg-shared-livekit-and-deadline-waits.md)

The shared-server half is what this node does for Bazel; the deadline waits stay open.

## Scope

- [x] Add `test:livekit` to `.bazelrc` (forward `LIVEKIT_TESTKIT_WS_URL`, limit parallel jobs as nextest did) and `livekit` to the known capabilities.
- [x] Write `scripts/bazel-livekit.sh`.
- [x] Tag the 25 compat files and the testkit's, then the daemon's seven, the lifecycle's two and the worktree-service's two; stage the binaries they start.
- [x] Carry over nextest's three permanently skipped LiveKit tests by name with their reasons, or fix them.
- [x] Swap the CI leg, keeping its name and its report.
- [x] Delete the exclusions and TODO files.
- [x] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

The files are `excluded`. CI runs `tddy-livekit-compat-tests` and the testkit with nextest against a shared server; the daemon's files start containers of their own.

### State B (Target)

All 37 files are `livekit` targets sharing the server `LIVEKIT_TESTKIT_WS_URL` names. A run without that variable fails at once instead of starting 37 containers.

### Delta (What's Changing)

- **tddy-livekit-compat-tests** (`packages/tddy-livekit-compat-tests`): 25 files run
- **tddy-daemon** (`packages/tddy-daemon`): 7 files run
- **tddy-livekit-testkit** (`packages/tddy-livekit-testkit`): 1 file runs
- **tddy-session-lifecycle** (`packages/tddy-session-lifecycle`): 2 files run
- **tddy-worktree-service** (`packages/tddy-worktree-service`): 2 files run
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [x] Add `test:livekit` to `.bazelrc` (forward `LIVEKIT_TESTKIT_WS_URL`, limit parallel jobs as nextest did) and `livekit` to the known capabilities.
2. [x] Write `scripts/bazel-livekit.sh`.
3. [x] Tag the 25 compat files and the testkit's, then the daemon's seven, the lifecycle's two and the worktree-service's two; stage the binaries they start.
4. [x] Carry over nextest's three permanently skipped LiveKit tests by name with their reasons, or fix them.
5. [x] Swap the CI leg, keeping its name and its report.
6. [x] Delete the exclusions and TODO files.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `scripts/bazel-livekit.test.ts`
  - line 39: uses a running server and leaves it running
  - line 59: starts a server when none is named, and stops it afterwards
  - line 76: stops the server it started when a test fails, and returns the failure
  - line 91: are not left out of Bazel
  - line 105: are all 37 of them `livekit` tests
  - line 115: runs scripts/bazel-livekit.sh and no cargo


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- This reverses the 2026-12-23 exclusion because its reason, that cargo still runs them, ends with this streak.
- **The `livekit` config limits a run to four tests against the one server** (`--local_test_jobs=4`, `--test-threads=1`), nextest's width on a four-core runner (one test per process, four at a time). Alternatives: Bazel's unlimited default (37 libtest processes beside each other) or a wider lane; both buy speed with the load-sensitive-server risk the nextest profile documents.
- **`bazel-capabilities.sh require livekit` checks `docker` and `curl`** — the tools starting or probing the server need. There is no check for "a server is reachable": `scripts/bazel-livekit.sh` starts one, and a test whose server dies fails loudly.
- **The suite's common room is named per fixture, not per process** (`session_room_cross_host_acceptance`): Bazel runs the `#[serial]` tests of one binary in one process, so daemon generations reused one lobby and fought over the same two fixed instance ids — the duplicate-identity fight the peer registry reads as the peer's departure. nextest never saw it (process-per-test names a fresh room); the change extends the suite's own fresh-per-run protection one level in. `remote_managed_worktree_cross_host_acceptance` and `split_session_resume_acceptance` share the `OnceLock` pattern and passed; if the collision ever bites them, the same change applies.
- **The three tests nextest permanently skipped are covered, none carried as a Bazel skip**: the testkit's two lib unit tests (`claimed_ports_are_quarantined_until_the_window_passes`, `fresh_ports_skip_quarantined_and_already_used_ones`) were filtered out of the LiveKit leg by its `kind(test)` filterset and already run hermetically on Bazel in `tddy-livekit-testkit-unit`; `clones_a_large_repository_with_every_byte_intact` (`real_git_interop.rs`) is `#[ignore = "throughput probe: seeds and transfers tens of MB on demand"]` — nextest skips ignored tests, libtest does the same, and it stays runnable on demand with `--test_arg=--ignored`.
- **The e2e leg's LiveKit entries move to the LiveKit filterset** (`rust-e2e.filterset` loses the ten daemon/session/worktree binaries; the LiveKit filterset gains them and `real_git_interop`): the ten ran twice otherwise — under nextest in the e2e shards and under Bazel in this leg — and the e2e shards start no LiveKit server any more. The `kill_livekit_after_seconds` drill input went with the server steps it drove; `scripts/livekit-ci-server.sh stop-after` keeps its own test.
- **The `Rust LiveKit e2e tests` job runs on ubuntu-24.04 through the Bazel check's recipe** (bazelisk, repository-cache restore, `--config=ci`): Bazel delivers the C/C++ toolchain and media sysroot hermetically (#1369), so the leg needs no nix and no `webrtc-prebuilt` action; the runner's docker starts the server.

## Refactoring Needed

None recorded yet.

## Validation Results

### Acceptance tests and the full LiveKit set (this PR, 2026-12-26)

- `scripts/bazel-livekit.test.ts`: 6/6 pass (Bun). The CI script tests list: 580 pass across four parts; the failures are host-environment ones only — the two known `prebundledDeps` (no `node_modules` here) and five `generated-code` drift-gate tests (`buf` is not on this host's PATH; they pass in the `Generated code` job).
- **All 37 `livekit` targets ran against a real LiveKit server** (container `tddy-livekit-testkit`, `ws://127.0.0.1:7880`) through `scripts/bazel-livekit.sh`: **37/37 pass, 188 tests, no suite skipped itself and nothing came from a cache** (the targets are tagged `external`, and the run used `--disk_cache=`). Per-suite counts equal the cargo files' non-ignored test functions — nothing silently missing.
- The cargo leg's own JUnit (master run 51437904496): 83 tests across the 26 compat/testkit suites — the same 26 suites now run the same counts under Bazel. The other 11 suites ran in the e2e/unit shards; the sampled JUnit predates #1325's split of `real_git_interop.rs` out of `remote_git_livekit_acceptance.rs` (12 → 8 + 4), which is why two counts differ from that sample — against the current files, Bazel runs every non-ignored test of all 37.
- Scoped Bazel gates, one crate at a time, `--jobs=8`: `//packages/tddy-worktree-service:all --test_tag_filters=-nonhermetic` 27/27 (its support module changed); clippy `-Dwarnings` + rustfmt aspects clean on its changed targets; `//tools/flat-dependencies/...` 3/3; `bz query 'kind("rust_test", //packages/...)'` loads with 1865 targets (1828 before, +37 livekit).
- Only CI can prove: the rewritten `Rust LiveKit e2e tests` job's own behaviour on a runner (docker, the Bazel cache restore, the JUnit publish), arm64, and macOS.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create PRD
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [x] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
