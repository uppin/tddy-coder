# Changeset: Lint every Rust target with clippy and rustfmt through Bazel

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 3 — one CI job, a script and two Bazel configs; the fix-up of whatever it finds
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 6/16
**PR:** [#1402](https://github.com/uppin/tddy-coder/pull/1402)

## Initial Discovery

[2026-12-26-bazel-only-rust-rust-lint-initial-discovery.md](./2026-12-26-bazel-only-rust-rust-lint-initial-discovery.md)

## Affected Packages

- **tddy-zed-extensions** (`packages/tddy-zed-extensions`): `large_enum_variant` on `ServerChoice`, reported by #1379
- **tddy-git-stub**: an empty, misspelt source file removed
- **tddy-index-daemon**, **tddy-session-driver**: a target for the unit tests of their binary (`bin_unit_tests`)
- **tddy-workflow-recipes**: a target for `build.rs`, which the lint did not reach

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-rust-lint.md](../../ft/build/1-WIP/PRD-2026-12-26-bazel-only-rust-rust-lint.md)
- [build/bazel.md](../../ft/build/bazel.md)

## Summary

A `Bazel lint` job in `.github/workflows/bazel.yml`, counted by the closing `Bazel` check, runs `scripts/bazel-lint.sh`. The script applies both aspects to every Rust rule `bazel query` finds, build scripts included, after proving on canary crates that each kind of violation is rejected. cargo's `Rust lint` in ci.yml is unchanged and stays required; Bazel runs on master and on `#forcebazel` until the streak has landed.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `Rust lint` is a required check and runs `cargo fmt` and `cargo clippy`. #1376 recorded an unused import that cargo's lint rejected while a Bazel clippy run on the same crate passed, so the Bazel lint must be proved to catch what cargo's does before it replaces it.

## Responsibility

This PR owns:

- `scripts/bazel-lint.sh [--fix-format] [<label>…]`
- `.bazelrc` configs `lint` (clippy, `-Dwarnings`) and `format` (rustfmt)
- the `Bazel lint` job
- `tools/lint-canary`: crates with one known violation each, which the lint must reject

## Boundaries

This PR does not touch:

- the required `Rust lint` job: cargo's lint stays until drop-cargo
- targets for the files `excluded_tests` leaves out (nodes 2, 4, 5, 10 and 13 own those)
- changing which lints are on: `-D warnings` and clippy's defaults stay
- the pre-push habits in AGENTS.md (drop-cargo rewrites those)
- adding example targets (release-build); once they exist the lint covers them with no change here

## Placement

**Streak:** `#bazel-only-rust` — 6 of 16
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust
**Why standalone:** its branch needs no other open PR of the streak. 15/16 drop-cargo needs it on `master` and is cut only then.

## Dependencies

None. This PR needs nothing another open PR of the streak delivers.

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `scripts/bazel-lint.sh [--fix-format] [<label>…]`: usage, exit statuses; body to implement
- `tools/lint-canary/canaries.txt`: the violations the lint must see; the crates are still to write
- `scripts/bazel-run.sh`: complete

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test drives this node's own files, with a stand-in `bazel` where a build would run
**Concurrent with:** 1/16 release-build (#1398), 2/16 capability-tests (#1399), 3/16 desktop-linux (#1400), 4/16 rust-analyzer-tests (#1404), 5/16 excluded-tests (#1401), 7/16 bazel-test-shards (#1403), 8/16 restructure-bazel (#1405), 9/16 coverage-bazel (#1406), 10/16 vm-tests (#1407)
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Scope

- [x] Reproduce #1376's miss: lint `tddy-sandbox-cgroups` with the unused import restored. Write down the cause; it decides what the canaries must cover.
- [x] Add the `lint` and `format` configs and the script.
- [x] Add the canary crates, tagged `manual`: library, test, `cfg(target_os)` code, the dual-API cfg, unformatted code.
- [x] Run it over the workspace and fix the findings.
- [x] Add the `Bazel lint` job; leave `Rust lint` as it is.
- [ ] Compare `Rust lint` and `Bazel lint` on one head of the PR (needs the CI run)
- [x] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [x] Guides and feature docs describe the new state

## The miss of #1376: cause

`--output_groups=clippy_checks` was missing. An aspect's checks are outputs of their own, so without the group Bazel applies
the aspect, runs no clippy and succeeds; the unused import printed as a rustc warning only. Reproduced on Linux on
`//packages/tddy-sandbox-cgroups:all` with the import restored: with the group and `-Dwarnings` the build fails on
`error: unused import`; with `-Dwarnings` and no group it succeeds. The file's `#![cfg(target_os = "linux")]`, the `:api`
cfg and test-only code are not causes on Linux. The canaries fail when the group is missing, and a script test pins it.

## What the Bazel lint does not cover

- **105 files** no target declares (`scripts/bazel-lint.sh --list-uncovered`): `excluded_tests` entries. rustfmt still
  checks them; clippy does not, nor support modules under `tests/<dir>/` that only they reach.
- `tddy-desktop` on Linux (7 targets, incompatible until desktop-linux lands).
- Code for macOS or Windows: a Linux lint compiles it empty, as cargo's Linux CI lint does.
- `cfg(not(tddy_bazel_api))`, the cargo branches of the `:api` dispatch.
- rustfmt is rules_rust's pinned nightly, not the stable one of cargo's lint.

## For drop-cargo (15/16): what it has to assert

- The job named `Rust lint` in ci.yml runs `scripts/bazel-lint.sh` and no cargo (the ruleset requires that name).
- `Bazel lint` leaves bazel.yml and the `Bazel` check's `needs`, so one head is linted once.
- `scripts/bazel-lint.sh --list-uncovered` prints nothing, and `MAY_STAY_UNCOVERED` is empty.
- `tddy-desktop`'s targets are not skipped on the lint runner.

## Technical Changes

### State A (Current)

`./dev cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo fmt --all -- --check`. No Bazel file mentions clippy or rustfmt.

### State B (Target)

A `Bazel lint` job in `.github/workflows/bazel.yml`, counted by the closing `Bazel` check, runs `scripts/bazel-lint.sh`. The script applies both aspects to every Rust rule `bazel query` finds, build scripts included, after proving on canary crates that each kind of violation is rejected. cargo's `Rust lint` in ci.yml is unchanged and stays required; Bazel runs on master and on `#forcebazel` until the streak has landed.

### Delta (What's Changing)

- **tddy-zed-extensions** (`packages/tddy-zed-extensions`): `large_enum_variant` on `ServerChoice`, reported by #1379
- **tddy-room-testkit**: nothing to do, master had already given it its dev dependencies
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [x] Cause of #1376's miss
2. [x] `lint` and `format` configs, the script, the canaries
3. [x] Workspace lint and its findings
4. [x] `Bazel lint` job and docs
5. [ ] Both lints green on one head in CI

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Passing

`scripts/bazel-lint.test.ts`, against a stand-in Bazel:

- lints and format-checks every Rust rule of the workspace in one build; lints only the targets given
- lints a manual target, and leaves out only the canaries
- a finding fails the run
- a canary that is accepted, rejected for something else, or carries a second finding fails the run
- a badly formatted test fails the run over everything; rustfmt gets command lines `bazel run` can start
- says how many files clippy did not see; that number never grows in any package
- `--fix-format` rewrites with the toolchain's rustfmt
- the `lint` config denies warnings; `lint` and `format` ask for their output groups
- `Bazel lint` runs the script and no cargo, is counted by `Bazel`, and finds its downloads in the cache

## Technical Debt & Production Readiness

See *What the Bazel lint does not cover*. `tddy-index-daemon`'s `answers_a_grpc_client_at_the_coordinate_it_serves`
failed once under load on this host (port race in `a_free_port`); fixed outside this PR.

## Decisions & Trade-offs

- Canaries rather than trust: a lint that silently passes is worse than none. Each must be rejected for one named finding.
- **Scope change (orchestrator):** the lint is a `Bazel lint` job of bazel.yml, not the required `Rust lint` job. The
  acceptance test that named ci.yml asserts the new job; drop-cargo takes over its old assertion.
- The lint covers the whole workspace, not the affected selection, as cargo's does.
- Targets come from `bazel query`, not `//...`, which skips `manual` build scripts.
- The files clippy cannot see are counted against per-package ceilings over the `excluded_tests` lists (no second list
  of files). A lower real count passes and is printed, so PRs that give files a target are not red; drop-cargo requires zero.
- `tests/fixtures/**` left the test targets' `srcs`: rustfmt_aspect checked data `cargo fmt` never formats.
- rustfmt also runs directly over the test, example, bench and build script roots, for the files no target declares.
- `ServerChoice::Configured` boxes its `LaunchSpec` rather than allowing `large_enum_variant`.
- Deleted `packages/tddy-git-stub/src/commands/orktree.rs` (0 bytes, no reference).
- rules_rust's pinned nightly rustfmt is kept; it agrees with cargo's on this tree.

## Refactoring Needed

None recorded yet.

## Validation Results

- Workspace lint on Linux, 2014 targets: clean, after the canaries were rejected.
- `bazel test` of code-restructuring, zed-extensions, git-stub, index-daemon, session-driver, stdio, workflow-recipes and
  `//tools/flat-dependencies`: pass but for the one port race above.
- Not verified: the `Bazel lint` job on a CI runner, macOS.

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
- [x] Run the touched packages' tests (one port race outside this PR, see Technical Debt)
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [x] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
