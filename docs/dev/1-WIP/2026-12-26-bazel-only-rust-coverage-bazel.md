# Changeset: Capture per-test coverage through Bazel for tddy-tools analyze

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — one crate, a spawned-process seam, instrumented builds, no existing end-to-end capture test
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 9/16
**PR:** [#1406](https://github.com/uppin/tddy-coder/pull/1406)

## Initial Discovery

[2026-12-26-bazel-only-rust-coverage-bazel-initial-discovery.md](./2026-12-26-bazel-only-rust-coverage-bazel-initial-discovery.md)

## Affected Packages

- **tddy-code-analysis** (`packages/tddy-code-analysis`): the instrumented test harnesses come from cargo or Bazel

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-coverage-bazel.md](../../ft/coder/1-WIP/PRD-2026-12-26-bazel-only-rust-coverage-bazel.md)
- [coder/rust-code-analysis.md](../../ft/coder/rust-code-analysis.md)

## Summary

`HarnessSource::for_crate` chooses by the crate's files. The Bazel variant builds the crate's `-unit` and `test-*` targets with `-Cinstrument-coverage`, finds the binaries with `cquery --output=files`, and runs them from their runfiles with the environment Bazel would give them.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `tddy-tools analyze` builds its instrumented tests with `cargo test --no-run`. Everything after that step works on harness binaries and does not care who built them.

## Responsibility

This PR owns:

- `tddy_code_analysis::harness_source::HarnessSource` and its Bazel variant
- `.bazelrc` config `coverage-harness`: instruments the crate under analysis

## Boundaries

This PR does not touch:

- the report, the CRAP score and duplicate-test detection
- `bazel coverage` and its lcov output

## Placement

**Streak:** `#bazel-only-rust` — 9 of 16
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust
**Why standalone:** its branch needs no other open PR of the streak. 15/16 drop-cargo needs it on `master` and is cut only then.

## Dependencies

None. This PR needs nothing another open PR of the streak delivers.

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `tddy_code_analysis::harness_source`: `HarnessSource::for_crate`, `instrumented_build_arguments`, `harnesses_from_query`; bodies to implement. Nothing calls them yet

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test drives this node's own files, with a stand-in `bazel` where a build would run
**Concurrent with:** 1/16 release-build (#1398), 2/16 capability-tests (#1399), 3/16 desktop-linux (#1400), 4/16 rust-analyzer-tests (#1404), 5/16 excluded-tests (#1401), 6/16 rust-lint (#1402), 7/16 bazel-test-shards (#1403), 8/16 restructure-bazel (#1405), 10/16 vm-tests (#1407)
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ⚠ DURING — [2026-09-09-coverage-rs-module-hygiene.md](../todo/2026-09-09-coverage-rs-module-hygiene.md)

The new module takes code out of `coverage.rs`; the rest of that entry stays.

### ⚠ DURING — [2026-12-06-coverage-capture-loses-spawned-child-profiles.md](../todo/2026-12-06-coverage-capture-loses-spawned-child-profiles.md)

Unchanged by who builds the harness; recorded, not fixed here.

### ⚠ DURING — [oversized-file-coverage.md](../../../packages/tddy-code-analysis/docs/code-issues/oversized-file-coverage.md)

The new module takes the harness build out of `coverage.rs`, so the file shrinks; the split it asks for is not done here.

## Scope

- [ ] Implement the choice and the Bazel argv.
- [ ] Parse the `cquery` output into `TestHarness` values.
- [ ] Run a harness from its runfiles root with `CARGO_MANIFEST_DIR` and the target's `env`; share the code that lists and runs tests.
- [ ] Check that source paths in llvm-cov's JSON map back to the repository.
- [ ] Add one real capture of a small crate as a test.
- [ ] Update `rust-code-analysis.md` and the `analyze-code-issues` skill.
- [ ] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

`build_instrumented_tests` spawns cargo with a generated `RUSTC_WRAPPER` and reads harness paths from cargo's JSON.

### State B (Target)

`HarnessSource::for_crate` chooses by the crate's files. The Bazel variant builds the crate's `-unit` and `test-*` targets with `-Cinstrument-coverage`, finds the binaries with `cquery --output=files`, and runs them from their runfiles with the environment Bazel would give them.

### Delta (What's Changing)

- **tddy-code-analysis** (`packages/tddy-code-analysis`): the instrumented test harnesses come from cargo or Bazel
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [ ] Implement the choice and the Bazel argv.
2. [ ] Parse the `cquery` output into `TestHarness` values.
3. [ ] Run a harness from its runfiles root with `CARGO_MANIFEST_DIR` and the target's `env`; share the code that lists and runs tests.
4. [ ] Check that source paths in llvm-cov's JSON map back to the repository.
5. [ ] Add one real capture of a small crate as a test.
6. [ ] Update `rust-code-analysis.md` and the `analyze-code-issues` skill.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments; unit for the Rust types.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `packages/tddy-code-analysis/src/harness_source.rs`
  - line 78: a_crate_without_a_build_file_gets_its_harnesses_from_cargo
  - line 90: a_crate_with_a_build_file_in_a_bazel_workspace_gets_them_from_bazel
  - line 112: the_bazel_build_instruments_only_the_crate_under_analysis
  - line 129: harness_paths_are_read_from_the_query_in_order
  - line 150: a_package_with_no_test_target_is_an_error_that_names_it


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- Direct harness binaries, not `bazel coverage`: the report needs coverage per test, and `bazel coverage` merges a target's tests into one lcov file.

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
