# Lint every Rust target with clippy and rustfmt through Bazel - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [build/bazel.md](../../build/bazel.md)

## Summary

The job runs `scripts/bazel-lint.sh`, which applies both aspects to every Rust target, tests and examples included, and first proves on canary crates that a violation in a library, a test and platform-gated code is rejected.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `Rust lint` is a required check and runs `cargo fmt` and `cargo clippy`. #1376 recorded an unused import that cargo's lint rejected while a Bazel clippy run on the same crate passed, so the Bazel lint must be proved to catch what cargo's does before it replaces it.

## Proposed Changes

### What's Changing

- `scripts/bazel-lint.sh [--fix-format] [<label>…]`
- `.bazelrc` configs `lint` (clippy, `-Dwarnings`) and `format` (rustfmt)
- the `Rust lint` job
- `tools/lint-canary`: crates with one known violation each, which the lint must reject

### What's Staying the Same

- changing which lints are on: `-D warnings` and clippy's defaults stay
- the pre-push habits in AGENTS.md (drop-cargo rewrites those)
- adding example targets (release-build); once they exist the lint covers them with no change here

## Impact Analysis

### Technical Impact

Today: `./dev cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo fmt --all -- --check`. No Bazel file mentions clippy or rustfmt.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Reproduce #1376's miss: lint `tddy-sandbox-cgroups` with the unused import restored. Write down the cause; it decides what the canaries must cover.
2. Add the `lint` and `format` configs and the script.
3. Add the canary crates, tagged `manual`, one per blind spot: library, test, `cfg(target_os)` code, the dual-API cfg.
4. Run it over the workspace and fix the findings, `ServerChoice` and `tddy-room-testkit` first.
5. Run cargo's lint and Bazel's on the same commit in CI once, compare, then drop cargo's.
6. Keep the job's name: the ruleset requires `Rust lint`.

## Acceptance Criteria

- [ ] `Rust lint` is green without cargo
- [ ] each canary violation is rejected

## References

- Changeset: [2026-12-26-bazel-only-rust-rust-lint.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-rust-lint.md)
