# Run the live rust-analyzer suites under Bazel with a pinned rust-analyzer - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [build/bazel.md](../../build/bazel.md)
- [coder/rust-code-restructuring.md](../../coder/rust-code-restructuring.md)

## Summary

`toolchain_on_path` also places rust-analyzer when Bazel names one. The 58 files are ordinary hermetic tests with `exclusive`-style resource limits, and the exclusion list for this crate is empty.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. 58 of the 150 test files Bazel leaves out need one thing: a `rust-analyzer` binary. They are the largest single reason the cargo test jobs still exist.

## Proposed Changes

### What's Changing

- `bazel/rust_analyzer.bzl`: rust-analyzer for the four host platforms, pinned by SHA-256, from the same release as the Rust toolchain
- `tddy_rust_crate(test_rust_analyzer = True)`
- `tddy_workspace_bins::toolchain::RUST_ANALYZER_ENV`, and `toolchain_on_path` placing that tool
- the serial group that keeps these suites from starving each other

### What's Staying the Same

- how the shipped engine chooses between cargo and Bazel (restructure-bazel)
- the rust-analyzer the nix shell provides

## Impact Analysis

### Technical Impact

Today: `toolchain_on_path` places cargo, rustc and rustfmt. 58 files are `excluded_tests`; nextest runs them in a serial `rust-analyzer` group.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Write `bazel/rust_analyzer.bzl` over `static.rust-lang.org`'s `rust-analyzer` component for the version `MODULE.bazel` pins.
2. Add `test_rust_analyzer` to the macro: the binary as data, `TDDY_TOOLCHAIN_RUST_ANALYZER` in the run environment.
3. Place it in `toolchain_on_path`; the sysroot's `rust-src` must be found too, or the standard library does not resolve.
4. Move the 58 files off `excluded_tests` in batches, running each batch with `--runs_per_test=3`.
5. Give them CPU and memory tags so the scheduler does not run a dozen indexers at once.
6. Delete the 58 `excluded` lines and the TODO file.

## Acceptance Criteria

- [ ] the 58 files pass under Bazel with no rust-analyzer installed on the host
- [ ] the pin and the Rust toolchain version cannot drift apart unnoticed

## References

- Changeset: [2026-12-26-bazel-only-rust-rust-analyzer-tests.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-rust-analyzer-tests.md)
