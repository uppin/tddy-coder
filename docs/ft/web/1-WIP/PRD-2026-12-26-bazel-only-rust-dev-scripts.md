# Run ./test, ./verify, ./web-dev, ./run-index-daemon and snapshot builds on Bazel - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [web/local-web-dev.md](../../web/local-web-dev.md)
- [build/bazel.md](../../build/bazel.md)

## Summary

Arguments and `.verify-result.txt` stay; the build is Bazel. The launchers stage through `scripts/bazel-bins.sh`. Snapshot mode refuses `bazel build` and `bazel test` as it refuses cargo.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. The commands every developer and agent types build with cargo. They have to keep their arguments: skills, docs and habits all say `./test -p <pkg>`.

## Proposed Changes

### What's Changing

- `scripts/bazel-test.sh`: cargo-style arguments (`-p`, `--test`, `-- <name>`) mapped to Bazel targets
- `scripts/bazel-package.sh <cargo package>`: the Bazel package of a Cargo package name
- `./test`, `./verify`, `./web-dev`, `./run-index-daemon`, and the sibling binaries `./desktop-dev --build` stages
- `./snapshot-mode build-local` and its refusal of Rust builds

### What's Staying the Same

- replacing `tauri dev` in `./desktop-dev`, and `./release --desktop` (desktop-bundle)
- `./vm-tests` and `./run-vm-testkit` (vm-tests)
- AGENTS.md (drop-cargo)

## Impact Analysis

### Technical Impact

Today: Each script calls `cargo` inside the nix shell. `dev-runtime-binaries.sh` emits `-p` arguments. Snapshot mode refuses `cargo` and nothing else.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Write `scripts/bazel-package.sh` over the workspace members' manifests.
2. Write `scripts/bazel-test.sh` and point `./test` and `./verify` at it; a test filter that matches nothing must fail, as a green empty run misleads.
3. Switch `./web-dev`, `./run-index-daemon` and the sibling build of `./desktop-dev --build` to `scripts/bazel-bins.sh`; `dev-runtime-binaries.sh` becomes the `dev` set.
4. Switch `./snapshot-mode build-local`, extend the refusal and add Bazel files to its skew list.
5. Update `dev_script_contract.rs`, `dev_livekit_script.rs`, `askpass_helper_shipping.rs` and `detached_daemon_production.rs`.
6. Put the snapshot-mode tests, which no CI job runs, in the script-test list.

## Acceptance Criteria

- [ ] `./test -p tddy-core` works on a host without nix
- [ ] `./web-dev --build` starts a stack from Bazel-built binaries

## References

- Changeset: [2026-12-26-bazel-only-rust-dev-scripts.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-dev-scripts.md)
