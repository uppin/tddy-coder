# PRD: Bazel for the Rust crates — add a Bazel build beside cargo, starting with tddy-fs

**Date**: 2026-12-22
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust 1/11`

## Affected features

- Repository build (developer tooling): a second, host-only Bazel build of the Rust workspace beside
  nix + cargo. No product feature changes; `docs/ft/build/tddy-build.md` (tddy-build, the product's own
  engine) is unaffected.

## Summary

Bootstraps Bazel as a second, host-only build of the Rust workspace, next to nix + cargo: `.bazelversion`, `MODULE.bazel` with rules_rust and crate_universe resolving the real `Cargo.lock`, a `.bazelrc` whose disk cache is shared by every worktree on the host, the `tddy_rust_crate` macro, the acceptance runner every node is checked with, the developer guide, and the first crate — `tddy-fs`, the crate nearly every later crate depends on.

## Background

The operator wants Bazel and cargo side by side: cargo (with nix) stays the build CI runs and
developers use; Bazel builds the same crates without nix, on this host, sharing one disk cache across
worktrees, so its cost and caching can be judged on real crates before anything else moves. The
streak climbs the `cargo metadata` dependency graph wave by wave.

## Proposed changes

**Changing:** `tddy-fs` gain Bazel targets (library / binary + test targets). The repository gains the Bazel bootstrap.

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, CI workflows, and
the crates' Rust sources (except a Bazel-required path lookup, kept cargo-green).

## Impact analysis

- **Technical:** new Bazel files only; a Bazel-only diff runs the full cargo CI (`ci-web-only.ts` fails
  closed), which is the proof nothing in cargo broke.
- **Users / developers:** none unless they run Bazel. Bazel output bases live outside the tree; no
  `bazel-*` symlinks are created in the checkout.

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-22-bazel-rust-bootstrap.md`.

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/bootstrap.txt` exits 0 on this host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0
- [ ] Every test left out is recorded in a `docs/dev/todo/` file with its reason
- [ ] The PR's cargo CI is green
