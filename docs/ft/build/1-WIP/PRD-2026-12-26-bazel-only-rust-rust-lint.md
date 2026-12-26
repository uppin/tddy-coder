# Lint every Rust target with clippy and rustfmt through Bazel - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [build/bazel.md](../../build/bazel.md)

## Summary

A `Bazel lint` job in `.github/workflows/bazel.yml`, counted by the closing `Bazel` check, runs `scripts/bazel-lint.sh`. The script applies both aspects to every Rust rule `bazel query` finds, build scripts included, after proving on canary crates that each kind of violation is rejected. cargo's `Rust lint` in ci.yml is unchanged and stays required; Bazel runs on master and on `#forcebazel` until the streak has landed.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `Rust lint` is a required check and runs `cargo fmt` and `cargo clippy`. #1376 recorded an unused import that cargo's lint rejected while a Bazel clippy run on the same crate passed, so the Bazel lint must be proved to catch what cargo's does before it replaces it.

## Proposed Changes

### What's Changing

- `scripts/bazel-lint.sh [--fix-format] [<label>…]`
- `.bazelrc` configs `lint` (clippy, `-Dwarnings`) and `format` (rustfmt)
- the `Bazel lint` job of bazel.yml
- `tools/lint-canary`: crates with one known violation each, which the lint must reject

### What's Staying the Same

- the required `Rust lint` job: cargo's lint stays until drop-cargo
- changing which lints are on: `-D warnings` and clippy's defaults stay
- the pre-push habits in AGENTS.md (drop-cargo rewrites those)
- adding example targets (release-build); once they exist the lint covers them with no change here

## Impact Analysis

### Technical Impact

Today: `./dev cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo fmt --all -- --check`. No Bazel file mentions clippy or rustfmt.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Find why #1376's miss happened (the aspect's output group was not asked for).
2. Add the `lint` and `format` configs, the script and the canary crates.
3. Run it over the workspace and fix the findings.
4. Add the `Bazel lint` job beside cargo's `Rust lint`, and compare the two on one head.
5. drop-cargo then moves `Rust lint` to the script.

## Acceptance Criteria

- [ ] `Bazel lint` is green on a head where `Rust lint` is green
- [x] each canary violation is rejected
- [x] the files clippy cannot see are named and cannot grow

## References

- Changeset: [2026-12-26-bazel-only-rust-rust-lint.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-rust-lint.md)
