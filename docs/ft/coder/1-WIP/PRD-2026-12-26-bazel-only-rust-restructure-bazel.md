# Check restructures and index the code through Bazel in a Bazel workspace - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [coder/rust-code-restructuring.md](../../coder/rust-code-restructuring.md)
- [coder/warm-code-intelligence-daemon.md](../../coder/warm-code-intelligence-daemon.md)

## Summary

`RustBuild::of_workspace` picks Bazel when the root has a `MODULE.bazel` and every touched crate a `BUILD.bazel`, cargo otherwise, and never falls from one to the other. The Bazel gate builds the touched packages with rustc's JSON diagnostics; a crate move edits `BUILD.bazel` dependencies as it edits `Cargo.toml`.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `tddy-tools restructure` checks every move with `cargo check`, and rust-analyzer discovers the project through `cargo metadata`. Both would keep building this repository's Rust with cargo after the rest of the streak.

## Proposed Changes

### What's Changing

- `tddy_code_restructuring::rust_build::RustBuild` (`Cargo` or `Bazel`) and `RustBuild::of_workspace`
- the Bazel compile gate: argv, diagnostics and the words a refusal prints
- `linkedProjects` for rust-analyzer, from a generated `rust-project.json`
- `BUILD.bazel` and `MODULE.bazel` in the index daemon's watch list

### What's Staying the Same

- cargo workspaces of users: their behaviour and text do not change
- `tddy-build-rust`, which builds users' cargo projects by design
- coverage (coverage-bazel)
- the live rust-analyzer suites (rust-analyzer-tests); until those run under Bazel, cargo's CI jobs prove the cargo path unchanged

## Impact Analysis

### Technical Impact

Today: `run_check` spawns `cargo check --all-targets --message-format … -p <pkg>`. `owning_packages` returns Cargo names. `server_settings()` sends only `imports.*`. No code knows Bazel.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Implement `of_workspace` and `check_command`; carry the choice in the runner's options so it is made once.
2. Return package directories beside names from `owning_packages`.
3. Stream rustc's JSON from the Bazel gate and feed tidy the same typed diagnostics, units included; decide how warnings from cached actions reach it.
4. Teach crate moves to edit `BUILD.bazel` `deps` and `dev_deps`.
5. Generate `rust-project.json` with rules_rust's generator and pass it as `linkedProjects`; `launch` must learn the root.
6. Watch Bazel files in `tree_changes`; accept a Bazel root in `is_rust_workspace`.
7. Add `bazel` to the spawn record's allow-list and update the feature docs.

## Acceptance Criteria

- [ ] a restructure in this repository runs no cargo
- [ ] a restructure in a cargo workspace runs exactly the commands it runs today

## References

- Changeset: [2026-12-26-bazel-only-rust-restructure-bazel.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-restructure-bazel.md)
