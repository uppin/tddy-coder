# 2026-12-26 — Bazel builds the release set, the CI binaries and the web fixtures (`#bazel-only-rust` 1/16)

**Type:** Architecture Change
**PR:** [#1398](https://github.com/uppin/tddy-coder/pull/1398) · **Branch:** `feature/bazel-only-rust/release-build`
**Snapshot mode:** full

## Summary

`./release`, `Rust build`, `Rust build (arm64)` and the web shards build their binaries with Bazel and no longer run
`cargo build`. `scripts/bazel-bins.sh` copies each output to its Cargo name under `target/<profile>`, so `./install`,
`publish.sh`, the dev configs and the test fixtures read the same paths. The binaries use the system loader, so no nix
loader closure is shipped. `./release --desktop` and the desktop snapshot jobs still build with cargo.

## Technical changes

- `bazel/binaries.tsv` is the one table of `name`, label and sets; `scripts/bazel-bins.sh` builds from it.
  `tddy_rust_crate(examples = …)` gives each Cargo example an `example-<name>` target.
- CI: the `.github/actions/bazel-setup` composite action (cache restored under `bazel.yml`'s keys, never saved);
  a `profile` input on a manual run of `ci.yml` and `web.yml`; the cache feeds save only on `master`.
- VM guests that run `./release` get `pkg-config`, a bazelisk pinned by SHA-256 (`tddy_vm::guest_toolchain`) and the
  repository's `ci` Bazel config. A dist directory is complete without `nix-closure.tar.gz`.
- `tddy-vm` compiles the Buildroot toolchain `Dockerfile` in and pipes it to `docker build -`: a Bazel-built daemon
  has no source directory to read it from.

Guides: [bazel.md § Building binaries](../guides/bazel.md#building-binaries),
[ci.md § Running the release jobs from a branch](../guides/ci.md#running-the-release-jobs-from-a-branch).
Feature docs: [build/bazel.md](../../ft/build/bazel.md), [build/snapshot-release.md](../../ft/build/snapshot-release.md),
[vm/tddy-vm.md](../../ft/vm/tddy-vm.md).

## Not proven when this was written

The release build on arm64, the master-only jobs on Bazel's binaries and `./release` on macOS had no run.

**Master runs finish:** in the five workflows that run on `master`, `cancel-in-progress` is now true for `pull_request`
events only, so a merge no longer cancels the `master` run before it. `scripts/master-runs-finish.test.ts` pins it.
