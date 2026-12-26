# Changeset: Package snapshots from Bazel binaries without nix or patchelf

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 3 — two CI jobs and a portability check, exercised only on master
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 12/16
**PR:** [#1409](https://github.com/uppin/tddy-coder/pull/1409)

## Initial Discovery

[2026-12-26-bazel-only-rust-snapshot-packages-initial-discovery.md](./2026-12-26-bazel-only-rust-snapshot-packages-initial-discovery.md)

## Affected Packages

- No package: CI workflows, root scripts and `docs/dev/guides/`.

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-snapshot-packages.md](../../ft/build/1-WIP/PRD-2026-12-26-bazel-only-rust-snapshot-packages.md)
- [build/snapshot-release.md](../../ft/build/snapshot-release.md)

## Summary

The jobs check portability instead of creating it, then smoke, pack and upload. They install no nix; `dpkg-deb` comes with the runner.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. The Snapshot package jobs rewrite each binary's loader, strip its nix RPATH and downgrade glibc symbol versions, all because cargo linked it inside a nix shell. Bazel links against a Bullseye sysroot and the system loader.

## Responsibility

This PR owns:

- `scripts/check-portable-binary.sh <binary>… --glibc-max <version>`: fails on a nix path, an RPATH or a newer glibc symbol
- the two `Snapshot package` jobs
- deleting `scripts/downgrade-weak-glibc.py`

## Boundaries

This PR does not touch:

- the desktop bundles (desktop-bundle)
- what the snapshot release publishes: asset names stay

## Placement

**Streak:** `#bazel-only-rust` — 12 of 16
**Unit:** stack `release-build` — position 3 of 3 (1/16 · 11/16 · **12/16**)
**Base:** `feature/bazel-only-rust/dev-scripts`
**Snapshot mode:** full — the worktree builds Rust
**Why stacked:** release-build: the jobs package those files as they are. 11/16 and 12/16 depend on 1/16 and not on each other. They share one line because a stack is linear, so 12/16 lands after 11/16.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| 1/16 release-build (#1398) | the release set in the `tddy-release-<triple>` artifacts, built by Bazel | the jobs package those files as they are (behaviour) | rebuild or re-stage binaries |

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `scripts/check-portable-binary.sh --glibc-max <version> <binary>…`: usage, output, exit statuses; body to implement

## Green wave

**Wave:** 2 of 4
**Greenable independently:** yes, since #1398 landed on 2026-12-26 — it needs 1/16 release-build to deliver the release set in the `tddy-release-<triple>` artifacts, built by Bazel
**Concurrent with:** 11/16 dev-scripts (#1408), 13/16 livekit-tests (#1410), 14/16 desktop-bundle (#1411)
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ⚠ DURING — [2026-11-27-publish-sh-does-not-ship-tddy-ios-emulator.md](../todo/2026-11-27-publish-sh-does-not-ship-tddy-ios-emulator.md)

Looks already fixed: `package-deb.sh` reads install's list. Confirm and close it at wrap.

## Scope

- [x] Implement the check with `readelf`.
- [x] Replace the patching step in both jobs; write the measured floor to `glibc-floor.txt` as today.
- [x] Drop nix from both jobs; check `package-deb.sh` and the codex-acp download need nothing from it.
- [x] Update `snapshot-workflow.test.ts`.
- [x] Delete `downgrade-weak-glibc.py` and its callers.
- [ ] Before landing, run CI on this branch with `profile=release`, the input 1/16 release-build adds, and make both `Snapshot package` jobs pass: they run only on master otherwise. That input is in this branch already, because this PR is stacked on it.
- [ ] Dispatch `snapshot.yml` with `dry_run` on the merged commit and read the asset list.
- [x] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

`patchelf --set-interpreter --remove-rpath`, then `downgrade-weak-glibc.py`, then a smoke run on Ubuntu 22.04 and 24.04, all inside the nix shell.

### State B (Target)

The jobs check portability instead of creating it, then smoke, pack and upload. They install no nix; `dpkg-deb` comes with the runner.

### Delta (What's Changing)

- No package: CI workflows, root scripts and `docs/dev/guides/`.
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [x] Implement the check with `readelf`.
2. [x] Replace the patching step in both jobs; write the measured floor to `glibc-floor.txt` as today.
3. [x] Drop nix from both jobs; check `package-deb.sh` and the codex-acp download need nothing from it.
4. [x] Update `snapshot-workflow.test.ts`.
5. [x] Delete `downgrade-weak-glibc.py` and its callers.
6. [ ] Before landing, run CI on this branch with `profile=release`, the input 1/16 release-build adds, and make both `Snapshot package` jobs pass: they run only on master otherwise. That input is in this branch already, because this PR is stacked on it.
7. [ ] Dispatch `snapshot.yml` with `dry_run` on the merged commit and read the asset list.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `scripts/check-portable-binary.test.ts`
  - line 42: accepts binaries with the system loader and prints the highest glibc they need
  - line 54: refuses a loader from the nix store
  - line 63: refuses a library search path of its own
  - line 72: refuses a glibc newer than the oldest system supported, comparing versions as numbers
  - line 82: reports every faulty binary, not only the first
- `scripts/snapshot-packages-ci.test.ts`
  - line 20: checks the binaries and records the glibc they need
  - line 24: rewrites no binary
  - line 28: needs no nix
  - line 34: the script that downgraded glibc symbols is gone


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- Check instead of patch: a patch step hides a toolchain regression, a check reports it.
- The check's ceiling is glibc 2.31, the Bullseye sysroot Bazel links with, not the 2.25 measured today nor the 2.35 of Ubuntu 22.04: anything above 2.31 means the sysroot was not used, and a new use of a symbol at or below it is not a fault.
- The binaries are packed with mode 755. The artifact download drops modes, so the published tarball held 644 binaries, and the smoke accepted the resulting exit 126 without having run any of them. Names and layout are unchanged.
- The smoke runs the files extracted from the tarball, and is red on exit 126, 127 or above 128 (a signal). Exit 128 is `tddy-remote-git-repo`'s own answer to `--version`.
- `examples/echo_server` ships in the tarball, so it is checked and smoke-run like the rest.

## Refactoring Needed

None recorded yet.

## Validation Results

2026-12-26, on a Linux x86_64 host without nix, with the release sets of master's CI run on `b5c691211`:

- The check passes on all 12 binaries of each triple; both floors are 2.25. A host `/bin/ls` (glibc 2.38) and a shell script are refused.
- The x86_64 job's own steps, check then tarball then smoke (Docker, Ubuntu 22.04 and 24.04), pass. `bun install`, `bun run build` and `package-deb.sh` pass, and the `.deb` and tarball hold the same file list as that run's.
- aarch64 was not executed, only read with `readelf`.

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
- [ ] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
