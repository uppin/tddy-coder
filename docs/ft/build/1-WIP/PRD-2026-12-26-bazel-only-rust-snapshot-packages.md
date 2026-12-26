# Package snapshots from Bazel binaries without nix or patchelf - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [build/snapshot-release.md](../../build/snapshot-release.md)

## Summary

The jobs check portability instead of creating it, then smoke, pack and upload. They install no nix; `dpkg-deb` comes with the runner.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. The Snapshot package jobs rewrite each binary's loader, strip its nix RPATH and downgrade glibc symbol versions, all because cargo linked it inside a nix shell. Bazel links against a Bullseye sysroot and the system loader.

## Proposed Changes

### What's Changing

- `scripts/check-portable-binary.sh <binary>… --glibc-max <version>`: fails on a nix path, an RPATH or a newer glibc symbol
- the two `Snapshot package` jobs
- deleting `scripts/downgrade-weak-glibc.py`

### What's Staying the Same

- the desktop bundles (desktop-bundle)
- what the snapshot release publishes: asset names stay

## Impact Analysis

### Technical Impact

Today: `patchelf --set-interpreter --remove-rpath`, then `downgrade-weak-glibc.py`, then a smoke run on Ubuntu 22.04 and 24.04, all inside the nix shell.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Implement the check with `readelf`.
2. Replace the patching step in both jobs; write the measured floor to `glibc-floor.txt` as today.
3. Drop nix from both jobs; check `package-deb.sh` and the codex-acp download need nothing from it.
4. Update `snapshot-workflow.test.ts`.
5. Delete `downgrade-weak-glibc.py` and its callers.
6. Before landing, run CI on this branch with `profile=release`, the input 1/16 release-build adds, and make both `Snapshot package` jobs pass: they run only on master otherwise. That input is in this branch already, because this PR is stacked on it.
7. Dispatch `snapshot.yml` with `dry_run` on the merged commit and read the asset list.

## Acceptance Criteria

- [ ] both tarballs and both .deb files are built with no nix step
- [ ] a binary that would not start on Ubuntu 22.04 fails the job before it is packed
- [ ] both `Snapshot package` jobs are green on this branch before it lands, and on the first master run after

## References

- Changeset: [2026-12-26-bazel-only-rust-snapshot-packages.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-snapshot-packages.md)
