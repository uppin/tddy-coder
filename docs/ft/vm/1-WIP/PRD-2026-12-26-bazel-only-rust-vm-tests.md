# Run the QEMU suites through Bazel - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [vm/tddy-vm.md](../../vm/tddy-vm.md)

## Summary

The legs run `scripts/bazel-vm-tests.sh <suite> --expect <n>`, which fails when fewer tests ran than expected. The 12 `qemu-img` targets run in the same workflow. The builder guest runs `./release` alone.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `vm-tests.yml` runs its suites with `cargo test`. Their Bazel targets exist but every test in them is `#[ignore]`d, so they pass having run nothing, and the testkit finds the repository through a path Bazel fixes at compile time.

## Proposed Changes

### What's Changing

- `scripts/bazel-vm-tests.sh`: the `qemu` set with `--ignored`, one guest at a time, streamed
- `TestkitLayout::at_repo_root` and the `TDDY_VM_REPO_ROOT` variable
- `./vm-tests`, `./run-vm-testkit` and `vm-tests.yml`
- removing the redundant cargo build inside the builder guest

### What's Staying the Same

- booting guests in the ordinary Bazel run
- who builds `tddy-dist` or what `./release` runs (release-build): these suites boot whatever binaries they are handed

## Impact Analysis

### Technical Impact

Today: Three matrix legs run `./dev cargo test … -- --ignored` and grep `test result: ok. N passed`. 12 `qemu` targets are built and never run. The guest runs `./release` and a redundant `cargo build`.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Give `TestkitLayout` a root it can be told, and set it from the script.
2. Write the script: `--config=qemu`, `--test_arg=--ignored`, `--local_test_jobs=1`, a 90-minute timeout, `--test_output=streamed`.
3. Run `vm_library_acceptance` as a `qemu` target and drop its exclusion.
4. Switch the three legs, `./vm-tests` and `./run-vm-testkit`.
5. Drop the second build in the builder guest. If release-build has landed, check that Bazel's downloads work in the guest.
6. Run the 12 `qemu-img` targets in the workflow; delete the VM TODO files.

## Acceptance Criteria

- [ ] the three legs pass with the counts they expect today
- [ ] an accidental zero-test run fails

## References

- Changeset: [2026-12-26-bazel-only-rust-vm-tests.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-vm-tests.md)
