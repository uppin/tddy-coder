# Changeset: Run the QEMU suites through Bazel

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 4 — three crates, real guests, a CI workflow and two root scripts
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 10/16
**PR:** [#1407](https://github.com/uppin/tddy-coder/pull/1407)

## Initial Discovery

[2026-12-26-bazel-only-rust-vm-tests-initial-discovery.md](./2026-12-26-bazel-only-rust-vm-tests-initial-discovery.md)

## Affected Packages

- **tddy-vm-testkit** (`packages/tddy-vm-testkit`): finds the repository at run time; the builder guest builds once, with `./release`; its five suites are `qemu` targets
- **tddy-e2e** (`packages/tddy-e2e`): its three VM suites are `qemu` targets
- **tddy-vm-build** (`packages/tddy-vm-build`): its two CLI suites are `qemu` targets

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-vm-tests.md](../../ft/vm/1-WIP/PRD-2026-12-26-bazel-only-rust-vm-tests.md)
- [vm/tddy-vm.md](../../ft/vm/tddy-vm.md)

## Summary

The legs run `scripts/bazel-vm-tests.sh <suite> --expect <n>`, which fails unless exactly that many tests passed. The tests that drive `qemu-img` and boot nothing (13 targets, 81 tests) are a fourth leg of the same workflow. The builder guest runs `./release` alone.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `vm-tests.yml` runs its suites with `cargo test`. Their Bazel targets exist but every test in them is `#[ignore]`d, so they pass having run nothing, and the testkit finds the repository through a path Bazel fixes at compile time.

## Responsibility

This PR owns:

- `scripts/bazel-vm-tests.sh`: the `qemu` set with `--ignored`, one guest at a time, streamed
- `TestkitLayout::at_repo_root` and the `TDDY_VM_REPO_ROOT` variable
- `./vm-tests`, `./run-vm-testkit` and `vm-tests.yml`
- removing the redundant cargo build inside the builder guest

## Boundaries

This PR does not touch:

- booting guests in the ordinary Bazel run
- who builds `tddy-dist` or what `./release` runs (release-build): these suites boot whatever binaries they are handed

## Placement

**Streak:** `#bazel-only-rust` — 10 of 16
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust
**Why standalone:** its branch needs no other open PR of the streak. 15/16 drop-cargo needs it on `master` and is cut only then.

## Dependencies

None. This PR needs nothing another open PR of the streak delivers.

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `scripts/bazel-vm-tests.sh`: usage, exit statuses; body to implement
- `tddy_vm_testkit::layout::{REPO_ROOT_ENV, repo_root_from}`: the signature; body to implement
- `scripts/bazel-run.sh`: complete

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test drives this node's own files, with a stand-in `bazel` where a build would run
**Concurrent with:** 1/16 release-build (#1398), 2/16 capability-tests (#1399), 3/16 desktop-linux (#1400), 4/16 rust-analyzer-tests (#1404), 5/16 excluded-tests (#1401), 6/16 rust-lint (#1402), 7/16 bazel-test-shards (#1403), 8/16 restructure-bazel (#1405), 9/16 coverage-bazel (#1406)
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-vm.md](../todo/2026-12-22-bazel-tests-tddy-vm.md)

`vm_library_acceptance` runs.

### ✅ RESOLVED HERE — [2026-12-22-bazel-tests-tddy-vm-build.md](../todo/2026-12-22-bazel-tests-tddy-vm-build.md)

Nothing was left open in it.

### ✅ RESOLVED HERE — [2026-09-16-three-comments-claim-release-does-not-build-the-sandbox-runner.md](../todo/2026-09-16-three-comments-claim-release-does-not-build-the-sandbox-runner.md)

The redundant guest build and its comments go.

## Scope

- [x] Give `TestkitLayout` a root it can be told, and set it from the script.
- [x] Write the script: `--config=qemu`, `--test_arg=--ignored`, `--local_test_jobs=1`, a 90-minute timeout, `--test_output=streamed`.
- [x] Run `vm_library_acceptance` as a `qemu` target and drop its exclusion.
- [x] Switch the three legs, `./vm-tests` and `./run-vm-testkit`.
- [x] Drop the second build in the builder guest. If release-build has landed, check that Bazel's downloads work in the guest. (checked in a `debian:12` container, not in a booted guest)
- [x] Run the 12 `qemu-img` targets in the workflow; delete the VM TODO files. (the leg is written; its first run is CI's)
- [x] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

Three matrix legs run `./dev cargo test … -- --ignored` and grep `test result: ok. N passed`. 12 `qemu` targets are built and never run. The guest runs `./release` and a redundant `cargo build`.

### State B (Target)

Four matrix legs run `scripts/bazel-vm-tests.sh`, which fails unless exactly `--expect` tests passed. The `qemu-img` tests run in one of them. The builder guest runs `./release` alone.

### Delta (What's Changing)

- **tddy-vm-testkit**, **tddy-e2e**, **tddy-vm-build**: see *Affected Packages*
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [x] Give `TestkitLayout` a root it can be told, and set it from the script.
2. [x] Write the script: `--config=qemu`, `--test_arg=--ignored`, `--local_test_jobs=1`, a 90-minute timeout, `--test_output=streamed`.
3. [x] Run `vm_library_acceptance` as a `qemu` target and drop its exclusion.
4. [x] Switch the three legs, `./vm-tests` and `./run-vm-testkit`.
5. [x] Drop the second build in the builder guest. If release-build has landed, check that Bazel's downloads work in the guest. (checked in a `debian:12` container, not in a booted guest)
6. [x] Run the 12 `qemu-img` targets in the workflow; delete the VM TODO files. (the leg is written; its first run is CI's)

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments; unit for the Rust types.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Passing

- `packages/tddy-vm-testkit/tests/named_repo_root_unit.rs`
  - line 13: a_named_repository_root_wins_over_the_path_compiled_in
  - line 22: without_a_name_the_root_is_two_directories_above_the_crate
- `scripts/bazel-vm-tests.test.ts`
  - line 45: runs the suite's ignored tests, one at a time, with their output streamed
  - line 66: tells the test kit where the repository is, because Bazel compiled another path in
  - line 77: a run with fewer passes than expected fails and shows both counts
  - line 89: a suite nobody listed is refused before Bazel runs
  - line 102: a missing base image fails before Bazel runs
  - line 117: fails when Bazel %s (runs no test, prints a cached result, says a test is skipping, reports no result)
  - line 134: fails when a suite of the whole set reported no result
  - line 146: fails when Bazel fails, whatever was printed
  - line 158: an expected count that is no number is refused
  - line 172: every suite with --all, each with its ignored tests
  - line 185: the qemu-img targets with --qemu-img, which boot nothing and need no image
  - line 199: gives the tests this shell's PATH and the image as an absolute path
  - line 214: %s runs them through scripts/bazel-vm-tests.sh and builds nothing with cargo
  - line 226: no VM suite is left out of Bazel
  - line 230: the builder guest builds once, with ./release

## Technical Debt & Production Readiness

- Bazel runs no `qemu` target outside this workflow, which is not a required check. Once cargo leaves CI,
  the 81 `qemu-img` tests run only here (`cargo test` runs them in the required checks today).

## Decisions & Trade-offs

- The count check moves from the workflow into the script, so a developer's run is held to it too. The
  script also fails a run in which no test passed, a target ran none, fewer targets reported than were
  asked for, Bazel reported a cached result, or a test printed that it is skipping.
- The suites are derived from the `qemu-test` lines of `bazel/acceptance/` and each file's `#[ignore]`s,
  so there is no second list to drift. They are the ten suites the old `./vm-tests` named.
- A `--qemu-img` set and a fourth leg run the tests that boot nothing: the 12 `qemu-img` targets and
  `vm_library_acceptance`, 81 tests. That file's one ignored test needs `qemu-img` and the cloud image,
  so it is a second step of the same leg (`--expect 1`).
- `vm_library_acceptance` is a `qemu` target, as scoped. Its four tests that need no qemu run only in that
  target under Bazel; splitting the file would keep them hermetic.
- A target gets 90 minutes, and 10 hours for the three suites that build inside a guest (the builder bake
  allows 3 hours and `./release` 4).
- `scripts/bazel-run.sh` cleans `PATH`, so the script hands the tests the caller's `PATH` and `HOME`. The
  workflow runs it under `./dev`, so the guests use the same nix qemu as before.
- The contract test *the builder guest builds once* reads `recipes.rs`, where release-build (#1398) moved
  the guest's `./release` command.
- The builder guest no longer realises the nix dev shell (`./dev true` and its retry loop): only the cargo
  build used it. `recipes_unit`'s `warms_the_workspace_dev_shell_only_in_the_builder` is now
  `realises_no_dev_shell_in_either_child`.
- `webrtc-prebuilt.test.ts` no longer expects `vm-tests.yml` to use the prebuilt libwebrtc action: the
  workflow compiles nothing with cargo.
- `tddy_host_vm_acceptance` takes its source directory from the test kit's `repo_root`, since its own
  compile-time manifest path is gone under Bazel.
- The guest recipes need nothing new for `./release`: see *Validation Results*.
- The three TODO records under *Prerequisites* are deleted, as scoped.

## Refactoring Needed

None recorded yet.

## Validation Results

All on a Linux x86_64 host with no `/dev/kvm` and no QEMU: **no guest was booted and no `qemu-img` test ran.**

- `scripts/bazel-vm-tests.test.ts`: 20 pass. The *CI script tests* list: 483 pass, 2 `prebundledDeps` fail
  (no `node_modules` on this host).
- Bazel, non-`nonhermetic` tests: `tddy-vm` 18, `tddy-vm-build` 2, `tddy-vm-testkit` 9, `tddy-e2e` 22 targets
  pass. Clippy `-Dwarnings` and rustfmt are clean on the three changed crates.
- All 22 `qemu-test` targets build. `--list` of each binary gives the counts in the workflow: boot control 6,
  the cloud-init filter 1, the image chain 1, 81 non-ignored, `vm_library_acceptance` 1 ignored.
- `vm_library_acceptance`'s four non-ignored tests pass as a `qemu` target.
- `scripts/bazel-vm-tests.sh --qemu-img --filter <a test that needs no qemu>` ran with real Bazel: 13 targets,
  1 test passed.
- The builder guest's `./release`, in a `debian:12` container with its packages and the pinned bazelisk,
  limited to 6 CPUs and 8 GB (the builder VM's size): 2780 actions, 21 m 38 s, 12 binaries; output base
  6.8 GB, repository cache 0.8 GB.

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
