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
- **tddy-index-daemon** (`packages/tddy-index-daemon`): a capture's notes reach its clients (`AnalyzeEvent.capture_notice`), and Bazel and harness errors have a status

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-coverage-bazel.md](../../ft/coder/1-WIP/PRD-2026-12-26-bazel-only-rust-coverage-bazel.md)
- [coder/rust-code-analysis.md](../../ft/coder/rust-code-analysis.md)

## Summary

`HarnessSource::for_crate` chooses by the crate's files. The Bazel variant builds the package's `rust_test` targets with coverage instrumentation, finds the binaries with `cquery --output=files`, and runs them from their runfiles with the environment Bazel would give them.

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

- [x] Implement the choice and the Bazel argv.
- [x] Parse the `cquery` output into `TestHarness` values.
- [x] Run a harness from its runfiles root with `CARGO_MANIFEST_DIR` and the target's `env`; share the code that lists and runs tests.
- [x] Check that source paths in llvm-cov's JSON map back to the repository.
- [x] Add one real capture of a small crate as a test.
- [x] Update `rust-code-analysis.md` and the `analyze-code-issues` skill.
- [x] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

`build_instrumented_tests` spawns cargo with a generated `RUSTC_WRAPPER` and reads harness paths from cargo's JSON.

### State B (Target)

`HarnessSource::for_crate` chooses by the crate's files. The Bazel variant (`harness_source/bazel.rs`) asks `bazel query` for the package's `rust_test` targets, builds them under `--config=coverage-harness` filtered to the package, reads the binaries from `cquery --output=files`, and hands each to the capture with its runfiles as working directory, the environment `bazel test` gives it and its `args`. The cargo variant (`harness_source/cargo.rs`) is what it was. Listing and running tests is shared (`harness_source.rs`). What a capture does not run is printed by name (`harness_source/bazel/not_run.rs`).

### What goes with drop-cargo (15/16)

- the file `harness_source/cargo.rs`, its `mod cargo;`, and `HarnessSource::Cargo` with its arm in `build`
- `HarnessSource::for_crate`'s fallthrough: a crate that is not a Bazel package becomes an error
- `Environment::Inherited` and its arm in `TestHarness::command`
- `AnalysisError::Cargo` and `AnalysisError::MissingLlvmTool`, with their arms in `tddy-index-daemon/src/status.rs`
- `coverage.rs`: `cargo_manifest_dir`'s test for `Cargo.toml` (a crate is then named by its `BUILD.bazel`), the
  `cargo/registry/` and `cargo/git/` entries of `FOREIGN_SOURCE_MARKERS`, and the test of them
- the doc lines that describe cargo: `analyze_cli.rs` on `--path`, `rust-code-analysis.md` § Who builds the tests,
  the `analyze-code-issues` skill

`which` and `tddy-sandbox-fixtures` stay: the Bazel variant and its tests use both.

### Delta (What's Changing)

- **tddy-code-analysis** (`packages/tddy-code-analysis`): the instrumented test harnesses come from cargo or Bazel
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [x] Implement the choice and the Bazel argv.
2. [x] Parse the `cquery` output into `TestHarness` values.
3. [x] Run a harness from its runfiles root with `CARGO_MANIFEST_DIR` and the target's `env`; share the code that lists and runs tests.
4. [x] Check that source paths in llvm-cov's JSON map back to the repository.
5. [x] Add one real capture of a small crate as a test.
6. [x] Update `rust-code-analysis.md` and the `analyze-code-issues` skill.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments; unit for the Rust types.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### The contract tests, passing

They failed before this PR's implementation and pass with it.

- `packages/tddy-code-analysis/src/harness_source.rs`
  - line 267: a_crate_without_a_build_file_gets_its_harnesses_from_cargo
  - line 279: a_crate_with_a_build_file_in_a_bazel_workspace_gets_them_from_bazel
  - line 338: the_bazel_build_instruments_only_the_crate_under_analysis
  - line 365: harness_paths_are_read_from_the_query_in_order
  - line 386: a_package_with_no_test_target_is_an_error_that_names_it

Added with the implementation: the Bazel variant's tests against a stand-in `bazel` (`harness_source/bazel.rs`),
the source path mapping (`coverage.rs`), the notes on the console and in the daemon's events, and
`scripts/bazel-coverage-check.test.ts`.

## Technical Debt & Production Readiness

- `coverage.rs` is at 612 production lines of a 500 budget (785 before); the record is narrowed, not closed.
- The cargo path has no real capture anywhere in CI, as before.

## Decisions & Trade-offs

- Direct harness binaries, not `bazel coverage`: the report needs coverage per test, and `bazel coverage` merges a target's tests into one lcov file.
- Every `rust_test` target the platform can build is run, `manual` and `nonhermetic` ones too, as the cargo path
  runs every test. A capability the host lacks shows as a failed test. Incompatible targets are named, not built.
  Alternative: leave the capability targets out unless asked, which would report their code as uncovered.
- A target's `args` are honoured, as `bazel test` does, and the tests they leave out are named.
- A harness gets the environment `bazel test` would give it, not the caller's. Only a `nonhermetic` target gets
  the host's `PATH`. Alternative: inherit the caller's environment, which makes a capture depend on the shell.
- The instrumented build has an output tree of its own (`--platform_suffix=coverage-harness`), at the cost of a
  second build of the dependencies. Alternative: share the normal tree, which replaces its outputs.
- `llvm-cov` and `llvm-profdata` come from the workspace's Rust toolchain (rules_rust names them in the
  environment of a test built for coverage), not from `PATH`: their version matches the compiler.
- A Bazel capture needs `build:coverage-harness` in the workspace's `.bazelrc` and a launcher (`TDDY_BAZEL`,
  `bazel` or `bazelisk`). Either missing is an error.
- A Bazel harness is named by its target label, so per-test ids differ from a cargo capture's of the same crate.
- A cargo harness now runs from the crate's directory, as under `cargo test`; before, only the listing did.
- Outside the one-crate scope: the index daemon gets a `capture_notice` event, so that the notes are not dropped
  for its clients.
- Errors from Bazel and from the llvm tools have their own variants; the latter used to read `cargo failed`.
- The moved code was cut by line ranges, not with `tddy-tools restructure`, which needs cargo on this host.
- The real capture is a script step on the Bazel shard that builds `tddy-tools`
  (`scripts/bazel-coverage-check.ts`). Alternatives: a job of its own, which takes a runner; a Rust test that
  starts Bazel from inside `bazel test`, which is not hermetic and needs a nested server. It therefore runs only
  where the Bazel check does: on `master` and on `#forcebazel`.

## Refactoring Needed

None recorded yet.

## Validation Results

Scoped, with Bazel and Bun on a Linux x86_64 host; no cargo.

- `bazel test //packages/tddy-code-analysis:all //packages/tddy-index-daemon:all --test_tag_filters=-nonhermetic`:
  pass. clippy and rustfmt aspects with `-Dwarnings` on both packages: clean.
- Script tests of the Bazel check: pass.
- Real captures with the built `tddy-tools`: `tddy-askpass` 2 tests, 1 file; `tddy-code-analysis` 76 tests,
  14 files, 362 functions of which 288 entered, report join 71.5% (259 of 362); `tddy-supervisor` 340 tests,
  56 files, none failed.
- Not checked: that a Bazel capture reports the same functions as a cargo capture of the same crate (no cargo
  here); macOS; the step on a GitHub runner.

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
