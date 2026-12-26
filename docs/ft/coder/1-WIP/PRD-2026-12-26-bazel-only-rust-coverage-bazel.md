# Capture per-test coverage through Bazel for tddy-tools analyze - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [coder/rust-code-analysis.md](../../coder/rust-code-analysis.md)

## Summary

`HarnessSource::for_crate` chooses by the crate's files. The Bazel variant builds the crate's `-unit` and `test-*` targets with `-Cinstrument-coverage`, finds the binaries with `cquery --output=files`, and runs them from their runfiles with the environment Bazel would give them.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `tddy-tools analyze` builds its instrumented tests with `cargo test --no-run`. Everything after that step works on harness binaries and does not care who built them.

## Proposed Changes

### What's Changing

- `tddy_code_analysis::harness_source::HarnessSource` and its Bazel variant
- `.bazelrc` config `coverage-harness`: instruments the crate under analysis

### What's Staying the Same

- the report, the CRAP score and duplicate-test detection
- `bazel coverage` and its lcov output

## Impact Analysis

### Technical Impact

Today: `build_instrumented_tests` spawns cargo with a generated `RUSTC_WRAPPER` and reads harness paths from cargo's JSON.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Implement the choice and the Bazel argv.
2. Parse the `cquery` output into `TestHarness` values.
3. Run a harness from its runfiles root with `CARGO_MANIFEST_DIR` and the target's `env`; share the code that lists and runs tests.
4. Check that source paths in llvm-cov's JSON map back to the repository.
5. Add one real capture of a small crate as a test.
6. Update `rust-code-analysis.md` and the `analyze-code-issues` skill.

## Acceptance Criteria

- [ ] `tddy-tools analyze` on a crate of this repository runs no cargo and reports the same functions
- [ ] a cargo-only crate is analysed as today

## References

- Changeset: [2026-12-26-bazel-only-rust-coverage-bazel.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-coverage-bazel.md)
