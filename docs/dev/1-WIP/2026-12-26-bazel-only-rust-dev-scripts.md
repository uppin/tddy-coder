# Changeset: Run ./test, ./verify, ./web-dev, ./run-index-daemon and snapshot builds on Bazel

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 4 — five root scripts with shared helpers, and the tddy-e2e contracts that pin them
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 11/16
**PR:** [#1408](https://github.com/uppin/tddy-coder/pull/1408)

## Initial Discovery

[2026-12-26-bazel-only-rust-dev-scripts-initial-discovery.md](./2026-12-26-bazel-only-rust-dev-scripts-initial-discovery.md)

## Affected Packages

- **tddy-e2e** (`packages/tddy-e2e`): script contracts pin Bazel instead of cargo
- **tddy-index-daemon** (`packages/tddy-index-daemon`): `detached_daemon_production` names the build step

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-dev-scripts.md](../../ft/web/1-WIP/PRD-2026-12-26-bazel-only-rust-dev-scripts.md)
- [web/local-web-dev.md](../../ft/web/local-web-dev.md)
- [build/bazel.md](../../ft/build/bazel.md)

## Summary

Arguments and `.verify-result.txt` stay; the build is Bazel. The launchers stage through `scripts/bazel-bins.sh`. Snapshot mode refuses `bazel build` and `bazel test` as it refuses cargo.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. The commands every developer and agent types build with cargo. They have to keep their arguments: skills, docs and habits all say `./test -p <pkg>`.

## Responsibility

This PR owns:

- `scripts/bazel-test.sh`: cargo-style arguments (`-p`, `--test`, `-- <name>`) mapped to Bazel targets
- `scripts/bazel-package.sh <cargo package>`: the Bazel package of a Cargo package name
- `./test`, `./verify`, `./web-dev`, `./run-index-daemon`, and the sibling binaries `./desktop-dev --build` stages
- `./snapshot-mode build-local` and its refusal of Rust builds

## Boundaries

This PR does not touch:

- replacing `tauri dev` in `./desktop-dev`, and `./release --desktop` (desktop-bundle)
- `./vm-tests` and `./run-vm-testkit` (vm-tests)
- AGENTS.md (drop-cargo)

## Placement

**Streak:** `#bazel-only-rust` — 11 of 16
**Unit:** stack `release-build` — position 2 of 3 (1/16 · **11/16** · 12/16)
**Base:** `master` — 1/16 release-build (#1398) landed there as a412ab7f9 on 2026-12-26
**Snapshot mode:** full — the worktree builds Rust
**Why stacked:** release-build: the launchers stage the `dev` set into `target/debug`.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| 1/16 release-build (#1398) | `scripts/bazel-bins.sh` and `bazel/binaries.tsv` | the launchers stage the `dev` set into `target/debug` (behaviour) | build binaries by itself |

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `scripts/bazel-test.sh`: usage, exit statuses; body to implement
- `scripts/bazel-package.sh`: usage, exit statuses; body to implement

## Green wave

**Wave:** 2 of 4
**Greenable independently:** yes, since #1398 landed on 2026-12-26 — it needs 1/16 release-build to deliver `scripts/bazel-bins.sh` and `bazel/binaries.tsv`
**Concurrent with:** 12/16 snapshot-packages (#1409), 13/16 livekit-tests (#1410), 14/16 desktop-bundle (#1411)
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ⚠ DURING — [2026-09-09-the-test-script-reports-green-on-a-red-suite.md](../todo/2026-09-09-the-test-script-reports-green-on-a-red-suite.md)

The new script must return Bazel's status through its `tee`; a test covers it.

### ⚠ DURING — [2026-09-09-keeping-target-from-overhogging-the-disk.md](../todo/2026-09-09-keeping-target-from-overhogging-the-disk.md)

`target/` shrinks to staged binaries; the entry's cargo half ends with drop-cargo.

## Scope

- [ ] Write `scripts/bazel-package.sh` over the workspace members' manifests.
- [ ] Write `scripts/bazel-test.sh` and point `./test` and `./verify` at it; a test filter that matches nothing must fail, as a green empty run misleads.
- [ ] Switch `./web-dev`, `./run-index-daemon` and the sibling build of `./desktop-dev --build` to `scripts/bazel-bins.sh`; `dev-runtime-binaries.sh` becomes the `dev` set.
- [ ] Switch `./snapshot-mode build-local`, extend the refusal and add Bazel files to its skew list.
- [ ] Update `dev_script_contract.rs`, `dev_livekit_script.rs`, `askpass_helper_shipping.rs` and `detached_daemon_production.rs`.
- [ ] Put the snapshot-mode tests, which no CI job runs, in the script-test list.
- [ ] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

Each script calls `cargo` inside the nix shell. `dev-runtime-binaries.sh` emits `-p` arguments. Snapshot mode refuses `cargo` and nothing else.

### State B (Target)

Arguments and `.verify-result.txt` stay; the build is Bazel. The launchers stage through `scripts/bazel-bins.sh`. Snapshot mode refuses `bazel build` and `bazel test` as it refuses cargo.

### Delta (What's Changing)

- **tddy-e2e** (`packages/tddy-e2e`): script contracts pin Bazel instead of cargo
- **tddy-index-daemon** (`packages/tddy-index-daemon`): `detached_daemon_production` names the build step
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [ ] Write `scripts/bazel-package.sh` over the workspace members' manifests.
2. [ ] Write `scripts/bazel-test.sh` and point `./test` and `./verify` at it; a test filter that matches nothing must fail, as a green empty run misleads.
3. [ ] Switch `./web-dev`, `./run-index-daemon` and the sibling build of `./desktop-dev --build` to `scripts/bazel-bins.sh`; `dev-runtime-binaries.sh` becomes the `dev` set.
4. [ ] Switch `./snapshot-mode build-local`, extend the refusal and add Bazel files to its skew list.
5. [ ] Update `dev_script_contract.rs`, `dev_livekit_script.rs`, `askpass_helper_shipping.rs` and `detached_daemon_production.rs`.
6. [ ] Put the snapshot-mode tests, which no CI job runs, in the script-test list.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `scripts/bazel-test-script.test.ts`
  - line 27: maps Cargo packages to Bazel packages, in the order asked
  - line 36: refuses a package no manifest declares
  - line 47: -p runs every test of each package, in one Bazel call
  - line 61: leaves out the tests that need a host capability
  - line 72: --test runs one integration test of the package
  - line 84: a name after -- picks tests by name
  - line 95: a name that matches no test fails
  - line 107: a package no manifest declares is refused before Bazel runs
  - line 119: returns Bazel's status and writes what it printed to .verify-result.txt
- `scripts/dev-scripts-bazel.test.ts`
  - line 16: ./%s builds nothing with cargo
  - line 22: ./%s runs its tests through scripts/bazel-test.sh
  - line 27: ./%s stages the binaries it starts through scripts/bazel-bins.sh
  - line 35: refuses a Bazel build of Rust, as it refuses a cargo one
  - line 39: counts a changed Bazel file as a Rust change


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- Keep the cargo-style arguments: changing them would break every skill and brief that quotes `./test -p`.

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
