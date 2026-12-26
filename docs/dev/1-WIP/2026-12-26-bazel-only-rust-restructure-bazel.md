# Changeset: Check restructures and index the code through Bazel in a Bazel workspace

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — three crates, a build-system seam through the runner, diagnostics parsing and server configuration
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 8/16
**PR:** [#1405](https://github.com/uppin/tddy-coder/pull/1405)

## Initial Discovery

[2026-12-26-bazel-only-rust-restructure-bazel-initial-discovery.md](./2026-12-26-bazel-only-rust-restructure-bazel-initial-discovery.md)

## Affected Packages

- **tddy-code-restructuring** (`packages/tddy-code-restructuring`): the compile gate, tidy and rust-analyzer settings choose a build system
- **tddy-index-daemon** (`packages/tddy-index-daemon`): watches Bazel files and loads a rust-project.json
- **tddy-lsp** (`packages/tddy-lsp`): launch settings may depend on the root

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-restructure-bazel.md](../../ft/coder/1-WIP/PRD-2026-12-26-bazel-only-rust-restructure-bazel.md)
- [coder/rust-code-restructuring.md](../../ft/coder/rust-code-restructuring.md)
- [coder/warm-code-intelligence-daemon.md](../../ft/coder/warm-code-intelligence-daemon.md)

## Summary

`RustBuild::of_workspace` picks Bazel when the root has a `MODULE.bazel` and every touched crate a `BUILD.bazel`, cargo otherwise, and never falls from one to the other. The Bazel gate builds the touched packages with rustc's JSON diagnostics; a crate move edits `BUILD.bazel` dependencies as it edits `Cargo.toml`.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `tddy-tools restructure` checks every move with `cargo check`, and rust-analyzer discovers the project through `cargo metadata`. Both would keep building this repository's Rust with cargo after the rest of the streak.

## Responsibility

This PR owns:

- `tddy_code_restructuring::rust_build::RustBuild` (`Cargo` or `Bazel`) and `RustBuild::of_workspace`
- the Bazel compile gate: argv, diagnostics and the words a refusal prints
- `linkedProjects` for rust-analyzer, from a generated `rust-project.json`
- `BUILD.bazel` and `MODULE.bazel` in the index daemon's watch list

## Boundaries

This PR does not touch:

- cargo workspaces of users: their behaviour and text do not change
- `tddy-build-rust`, which builds users' cargo projects by design
- coverage (coverage-bazel)
- the live rust-analyzer suites (rust-analyzer-tests); until those run under Bazel, cargo's CI jobs prove the cargo path unchanged

## Placement

**Streak:** `#bazel-only-rust` — 8 of 16
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust
**Why standalone:** its branch needs no other open PR of the streak. 15/16 drop-cargo needs it on `master` and is cut only then.

## Dependencies

None. This PR needs nothing another open PR of the streak delivers.

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `tddy_code_restructuring::{RustBuild, TouchedPackage, CheckCommand}`: types and signatures; three bodies to implement. Nothing calls them yet

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test drives this node's own files, with a stand-in `bazel` where a build would run
**Concurrent with:** 1/16 release-build (#1398), 2/16 capability-tests (#1399), 3/16 desktop-linux (#1400), 4/16 rust-analyzer-tests (#1404), 5/16 excluded-tests (#1401), 6/16 rust-lint (#1402), 7/16 bazel-test-shards (#1403), 9/16 coverage-bazel (#1406), 10/16 vm-tests (#1407)
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ⚠ DURING — [2026-10-17-index-daemon-toolchain-is-one-environment-for-every-root.md](../todo/2026-10-17-index-daemon-toolchain-is-one-environment-for-every-root.md)

A root-aware launch is a step towards it; the per-root environment itself is not done here.

### ⚠ DURING — [2026-10-09-lsp-registry-launches-rust-analyzer-unpinned-from-path.md](../todo/2026-10-09-lsp-registry-launches-rust-analyzer-unpinned-from-path.md)

Do not add a third launch policy.

### ⚠ DURING — [2026-10-09-restructure-baseline-omits-crates-a-move-re-points.md](../todo/2026-10-09-restructure-baseline-omits-crates-a-move-re-points.md)

The Bazel gate has the same gap as cargo's; recorded, not fixed here.

### ⚠ DURING — [duplication-compile-gate-baseline-packages-moves-files-across-crates.md](../../../packages/tddy-code-restructuring/docs/code-issues/duplication-compile-gate-baseline-packages-moves-files-across-crates.md)

`owning_packages` changes to return directories too; keep the change to one of the duplicated walks from making the other worse.

## Scope

- [ ] Implement `of_workspace` and `check_command`; carry the choice in the runner's options so it is made once.
- [ ] Return package directories beside names from `owning_packages`.
- [ ] Stream rustc's JSON from the Bazel gate and feed tidy the same typed diagnostics, units included; decide how warnings from cached actions reach it.
- [ ] Teach crate moves to edit `BUILD.bazel` `deps` and `dev_deps`.
- [ ] Generate `rust-project.json` with rules_rust's generator and pass it as `linkedProjects`; `launch` must learn the root.
- [ ] Watch Bazel files in `tree_changes`; accept a Bazel root in `is_rust_workspace`.
- [ ] Add `bazel` to the spawn record's allow-list and update the feature docs.
- [ ] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

`run_check` spawns `cargo check --all-targets --message-format … -p <pkg>`. `owning_packages` returns Cargo names. `server_settings()` sends only `imports.*`. No code knows Bazel.

### State B (Target)

`RustBuild::of_workspace` picks Bazel when the root has a `MODULE.bazel` and every touched crate a `BUILD.bazel`, cargo otherwise, and never falls from one to the other. The Bazel gate builds the touched packages with rustc's JSON diagnostics; a crate move edits `BUILD.bazel` dependencies as it edits `Cargo.toml`.

### Delta (What's Changing)

- **tddy-code-restructuring** (`packages/tddy-code-restructuring`): the compile gate, tidy and rust-analyzer settings choose a build system
- **tddy-index-daemon** (`packages/tddy-index-daemon`): watches Bazel files and loads a rust-project.json
- **tddy-lsp** (`packages/tddy-lsp`): launch settings may depend on the root
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [ ] Implement `of_workspace` and `check_command`; carry the choice in the runner's options so it is made once.
2. [ ] Return package directories beside names from `owning_packages`.
3. [ ] Stream rustc's JSON from the Bazel gate and feed tidy the same typed diagnostics, units included; decide how warnings from cached actions reach it.
4. [ ] Teach crate moves to edit `BUILD.bazel` `deps` and `dev_deps`.
5. [ ] Generate `rust-project.json` with rules_rust's generator and pass it as `linkedProjects`; `launch` must learn the root.
6. [ ] Watch Bazel files in `tree_changes`; accept a Bazel root in `is_rust_workspace`.
7. [ ] Add `bazel` to the spawn record's allow-list and update the feature docs.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments; unit for the Rust types.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `packages/tddy-code-restructuring/src/rust_build.rs`
  - line 102: a_workspace_without_a_module_file_is_checked_with_cargo
  - line 118: a_workspace_with_a_module_file_is_checked_with_bazel
  - line 139: a_bazel_workspace_whose_package_has_no_build_file_is_refused
  - line 160: cargo_checks_every_target_of_each_package_by_name
  - line 173: bazel_builds_every_target_of_each_package_by_directory
  - line 187: bazel_prints_machine_readable_diagnostics_when_asked
  - line 202: a_refusal_names_the_command_to_run_again


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- Refuse a half-Bazel workspace instead of falling back to cargo: fallbacks need explicit consent here, and a silent one would hide the thing this streak removes.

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
