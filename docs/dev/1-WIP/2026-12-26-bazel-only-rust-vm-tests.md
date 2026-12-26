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

- **tddy-vm-testkit** (`packages/tddy-vm-testkit`): finds the repository at run time; the builder guest builds with Bazel
- **tddy-e2e** (`packages/tddy-e2e`): its three VM suites run from Bazel
- **tddy-vm** (`packages/tddy-vm`): the guest build recipe

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-vm-tests.md](../../ft/vm/1-WIP/PRD-2026-12-26-bazel-only-rust-vm-tests.md)
- [vm/tddy-vm.md](../../ft/vm/tddy-vm.md)

## Summary

The legs run `scripts/bazel-vm-tests.sh <suite> --expect <n>`, which fails when fewer tests ran than expected. The 12 `qemu-img` targets run in the same workflow. The builder guest runs `./release` alone.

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

- [ ] Give `TestkitLayout` a root it can be told, and set it from the script.
- [ ] Write the script: `--config=qemu`, `--test_arg=--ignored`, `--local_test_jobs=1`, a 90-minute timeout, `--test_output=streamed`.
- [ ] Run `vm_library_acceptance` as a `qemu` target and drop its exclusion.
- [ ] Switch the three legs, `./vm-tests` and `./run-vm-testkit`.
- [ ] Drop the second build in the builder guest. If release-build has landed, check that Bazel's downloads work in the guest.
- [ ] Run the 12 `qemu-img` targets in the workflow; delete the VM TODO files.
- [ ] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

Three matrix legs run `./dev cargo test … -- --ignored` and grep `test result: ok. N passed`. 12 `qemu` targets are built and never run. The guest runs `./release` and a redundant `cargo build`.

### State B (Target)

The legs run `scripts/bazel-vm-tests.sh <suite> --expect <n>`, which fails when fewer tests ran than expected. The 12 `qemu-img` targets run in the same workflow. The builder guest runs `./release` alone.

### Delta (What's Changing)

- **tddy-vm-testkit** (`packages/tddy-vm-testkit`): finds the repository at run time; the builder guest builds with Bazel
- **tddy-e2e** (`packages/tddy-e2e`): its three VM suites run from Bazel
- **tddy-vm** (`packages/tddy-vm`): the guest build recipe
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [ ] Give `TestkitLayout` a root it can be told, and set it from the script.
2. [ ] Write the script: `--config=qemu`, `--test_arg=--ignored`, `--local_test_jobs=1`, a 90-minute timeout, `--test_output=streamed`.
3. [ ] Run `vm_library_acceptance` as a `qemu` target and drop its exclusion.
4. [ ] Switch the three legs, `./vm-tests` and `./run-vm-testkit`.
5. [ ] Drop the second build in the builder guest. If release-build has landed, check that Bazel's downloads work in the guest.
6. [ ] Run the 12 `qemu-img` targets in the workflow; delete the VM TODO files.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments; unit for the Rust types.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `packages/tddy-vm-testkit/tests/named_repo_root_unit.rs`
  - line 13: a_named_repository_root_wins_over_the_path_compiled_in
  - line 22: without_a_name_the_root_is_two_directories_above_the_crate
- `scripts/bazel-vm-tests.test.ts`
  - line 40: runs the suite's ignored tests, one at a time, with their output streamed
  - line 61: tells the test kit where the repository is, because Bazel compiled another path in
  - line 72: a run with fewer passes than expected fails and shows both counts
  - line 84: a suite nobody listed is refused before Bazel runs
  - line 97: a missing base image fails before Bazel runs
  - line 113: %s runs them through scripts/bazel-vm-tests.sh and builds nothing with cargo
  - line 124: no VM suite is left out of Bazel
  - line 128: the builder guest builds once, with ./release


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- The count check moves from the workflow into the script, so a developer's run is held to it too.

## Refactoring Needed

None recorded yet.

## Validation Results

None yet.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create PRD
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
