# Changeset: Package snapshots from Bazel binaries without nix or patchelf

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 3 — two CI jobs and a portability check, exercised only on master
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 12/16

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

- `scripts/check-portable-binary.sh <binary>… --glibc-max <version>`: fails on a nix path, an RPATH or a newer glibc symbol
- the two `Snapshot package` jobs
- deleting `scripts/downgrade-weak-glibc.py`

## Green wave

**Wave:** 2 of 4
**Greenable independently:** no — it needs 1/16 release-build (#1398) to deliver the release set in the `tddy-release-<triple>` artifacts, built by Bazel
**Concurrent with:** 11/16 dev-scripts (#1408), 13/16 livekit-tests, 14/16 desktop-bundle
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

- [ ] Implement the check with `readelf`.
- [ ] Replace the patching step in both jobs; write the measured floor to `glibc-floor.txt` as today.
- [ ] Drop nix from both jobs; check `package-deb.sh` and the codex-acp download need nothing from it.
- [ ] Update `snapshot-workflow.test.ts`.
- [ ] Delete `downgrade-weak-glibc.py` and its callers.
- [ ] Dispatch `snapshot.yml` with `dry_run` on the merged commit and read the asset list.
- [ ] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

`patchelf --set-interpreter --remove-rpath`, then `downgrade-weak-glibc.py`, then a smoke run on Ubuntu 22.04 and 24.04, all inside the nix shell.

### State B (Target)

The jobs check portability instead of creating it, then smoke, pack and upload. They install no nix; `dpkg-deb` comes with the runner.

### Delta (What's Changing)

- No package: CI workflows, root scripts and `docs/dev/guides/`.
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [ ] Implement the check with `readelf`.
2. [ ] Replace the patching step in both jobs; write the measured floor to `glibc-floor.txt` as today.
3. [ ] Drop nix from both jobs; check `package-deb.sh` and the codex-acp download need nothing from it.
4. [ ] Update `snapshot-workflow.test.ts`.
5. [ ] Delete `downgrade-weak-glibc.py` and its callers.
6. [ ] Dispatch `snapshot.yml` with `dry_run` on the merged commit and read the asset list.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

`scripts/check-portable-binary.test.ts`

- a binary with the system loader and an old enough glibc passes
- a binary whose loader is in the nix store is refused
- a binary with an RPATH is refused
- a binary that needs a newer glibc is refused and the symbol version is named
- every refused binary is reported, not only the first

`scripts/snapshot-packages-ci.test.ts`

- the package jobs check portability and rewrite nothing
- the package jobs install no nix
- the glibc floor in the package metadata is the one the check measured

## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- Check instead of patch: a patch step hides a toolchain regression, a check reports it.

## Refactoring Needed

None recorded yet.

## Validation Results

None yet.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create PRD
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] Decision recorded — acceptance tests self-reviewed against this changeset
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
