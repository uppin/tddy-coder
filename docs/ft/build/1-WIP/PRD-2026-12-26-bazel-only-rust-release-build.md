# Build the release set, the CI binaries and the web fixtures with Bazel - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [build/snapshot-release.md](../../build/snapshot-release.md)
- [build/bazel.md](../../build/bazel.md)

## Summary

`scripts/bazel-bins.sh` is the only thing that builds a shipped binary. `target/debug` and `target/release` are staging directories holding copies, so `install`, `publish.sh`, the dev configs and the test fixtures keep their paths. Binaries link against the Bullseye sysroot and the system loader, so no nix closure is packed.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `./release`, `Rust build`, `Rust build (arm64)` and the web shards each run `cargo build` and then copy binaries by name. Bazel already builds every one of those crates, but not the `examples/*.rs`, and nothing maps a shipped binary name to its Bazel label.

## Proposed Changes

### What's Changing

- `bazel/binaries.tsv`: the one table of `name → label → sets` (`release`, `dist`, `dev`, `fixtures`)
- `scripts/bazel-bins.sh --profile debug|release (--set <set> | --bin <name>…) --out <dir>`: builds and stages binaries under their Cargo names
- `tddy_rust_crate(examples = {…})`: an `example-<name>` target per Cargo example
- `./release` (without `--desktop`), the `Rust build` and `Rust build (arm64)` jobs, and the two fixture steps of `web.yml`
- `BuiltBinaries::from_dist_dir` accepting a dist directory without `nix-closure.tar.gz`
- a `profile` input on a manual CI run, so a branch can run the jobs that otherwise run only on master

### What's Staying the Same

- `./release --desktop` and the Snapshot desktop jobs (desktop-bundle)
- `./test`, `./web-dev`, `./run-index-daemon`, `./snapshot-mode` (dev-scripts)
- the Snapshot package jobs, which keep running patchelf on the new binaries unchanged (snapshot-packages)
- the VM test commands (vm-tests)

## Impact Analysis

### Technical Impact

Today: 13 cargo packages in `release:73-86`, `cargo build --workspace --bins --examples` in two CI jobs, two `cargo build` steps in `web.yml`. `rust-build` packs a nix loader closure and fails when `ldd` shows no `/nix/store` path.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Implement `scripts/bazel-bins.sh`: read `bazel/binaries.tsv`, run Bazel once with every label, copy each output (dereferenced, mode 755) to its Cargo name; examples go to `examples/`.
2. Add `examples` to `tddy_rust_crate` in `bazel/rust.bzl` and declare the four example targets; add their `build` lines to `bazel/acceptance/`.
3. Make `from_dist_dir` treat a missing `nix-closure.tar.gz` as `loader_closure: None`.
4. Switch `./release` to the script; it no longer needs the nix shell unless `--desktop` is given.
5. Switch `rust-build` and `rust-build-arm64`: disk reclaim, the Bazel cache restore from `bazel.yml`, `scripts/bazel-bins.sh`; drop the closure step, `webrtc-prebuilt` and rust-cache from both. The arm64 job is Bazel's first linux-aarch64 CI run: fix what it finds.
6. Switch the two `web.yml` steps, with the same cache restore; keep the step names `master-release-ci.test.ts` pins.
7. Update `master-release-ci.test.ts`, `webrtc-prebuilt.test.ts`, the four `tddy-e2e` shipping tests and `ci.yml`'s script-test list.
8. Read the asked-for profile in `scripts/ci-profile.sh` and pass it from `ci.yml`'s new input through the build gate. Then run CI on this branch with `profile=release` and make every job this PR changes pass there before it lands. A manual run publishes nothing: `snapshot.yml` publishes pushes only.

## Acceptance Criteria

- [ ] `./release` on a host without nix leaves the 13 shipped binaries in `target/release`
- [ ] both CI architectures upload the same artifact names as before
- [ ] no `cargo` command is left in `./release`, `rust-build`, `rust-build-arm64` or `web.yml`
- [ ] the first master run after this PR lands is green in `Rust build` and `Rust build (arm64)`

## References

- Changeset: [2026-12-26-bazel-only-rust-release-build.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-release-build.md)
