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
- **tddy-room-testkit** (`packages/tddy-room-testkit`): its test target lacks dev dependencies

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-rust-lint.md](../../ft/build/1-WIP/PRD-2026-12-26-bazel-only-rust-rust-lint.md)
- [build/bazel.md](../../ft/build/bazel.md)

## Summary

The job runs `scripts/bazel-lint.sh`, which applies both aspects to every Rust target, tests and examples included, and first proves on canary crates that a violation in a library, a test and platform-gated code is rejected.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `Rust lint` is a required check and runs `cargo fmt` and `cargo clippy`. #1376 recorded an unused import that cargo's lint rejected while a Bazel clippy run on the same crate passed, so the Bazel lint must be proved to catch what cargo's does before it replaces it.

## Responsibility

This PR owns:

- `scripts/bazel-lint.sh [--fix-format] [<label>…]`
- `.bazelrc` configs `lint` (clippy, `-Dwarnings`) and `format` (rustfmt)
- the `Rust lint` job
- `tools/lint-canary`: crates with one known violation each, which the lint must reject

## Boundaries

This PR does not touch:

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

- [ ] Reproduce #1376's miss: lint `tddy-sandbox-cgroups` with the unused import restored. Write down the cause; it decides what the canaries must cover.
- [ ] Add the `lint` and `format` configs and the script.
- [ ] Add the canary crates, tagged `manual`, one per blind spot: library, test, `cfg(target_os)` code, the dual-API cfg.
- [ ] Run it over the workspace and fix the findings, `ServerChoice` and `tddy-room-testkit` first.
- [ ] Run cargo's lint and Bazel's on the same commit in CI once, compare, then drop cargo's.
- [ ] Keep the job's name: the ruleset requires `Rust lint`.
- [ ] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

`./dev cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo fmt --all -- --check`. No Bazel file mentions clippy or rustfmt.

### State B (Target)

The job runs `scripts/bazel-lint.sh`, which applies both aspects to every Rust target, tests and examples included, and first proves on canary crates that a violation in a library, a test and platform-gated code is rejected.

### Delta (What's Changing)

- **tddy-zed-extensions** (`packages/tddy-zed-extensions`): `large_enum_variant` on `ServerChoice`, reported by #1379
- **tddy-room-testkit** (`packages/tddy-room-testkit`): its test target lacks dev dependencies
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [ ] Reproduce #1376's miss: lint `tddy-sandbox-cgroups` with the unused import restored. Write down the cause; it decides what the canaries must cover.
2. [ ] Add the `lint` and `format` configs and the script.
3. [ ] Add the canary crates, tagged `manual`, one per blind spot: library, test, `cfg(target_os)` code, the dual-API cfg.
4. [ ] Run it over the workspace and fix the findings, `ServerChoice` and `tddy-room-testkit` first.
5. [ ] Run cargo's lint and Bazel's on the same commit in CI once, compare, then drop cargo's.
6. [ ] Keep the job's name: the ruleset requires `Rust lint`.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `scripts/bazel-lint.test.ts`
  - line 37: lints and format-checks every target in one build when none is named
  - line 49: lints only the targets it is given
  - line 62: a finding fails the run
  - line 73: a canary the lint accepts fails the run, is named, and nothing else is linted
  - line 87: --fix-format rewrites the sources with the toolchain's rustfmt
  - line 101: the lint config denies every clippy warning
  - line 107: runs scripts/bazel-lint.sh and no cargo


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- Canaries rather than trust: the recorded miss has no known cause yet, and a lint that silently passes is worse than none.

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
