# PRD: Bazel for the Rust crates, streak 2 — run tddy-code-restructuring's and tddy-git-clone's remaining tests under Bazel

**Date**: 2026-12-22
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-2 15/19`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

`tddy-code-restructuring`'s 74 remaining test files run `fake_lsp` (n4's `test_bins`) over git repositories (the stub git, `#bazel-rust-2` n3–n13); its 21 skipped in-crate tests run `cargo` and `rustfmt`, which come from the Rust toolchain as test data (lesson 37's `CARGO` pattern, plus `RUSTFMT`). `tddy-git-clone`'s `clone_helper.rs` needs its own binary and git.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` put 55 crates on Bazel; this streak takes the crates behind `tddy-service` and the
tests streak 1 left out, one cause per PR.

## Proposed changes

**Changing:** `tddy-code-restructuring`, `tddy-git-clone` — their excluded tests run under Bazel.

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, CI workflows, and the crates'
Rust sources except where the changeset's Responsibility names a Bazel-required change (each kept cargo-green).

## Impact analysis

- **Technical:** Bazel files (and the named Rust changes); a Bazel-only diff runs the full cargo CI
  (`ci-web-only.ts` fails closed), which is the proof nothing in cargo broke.
- **Users / developers:** none unless they run Bazel.

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-22-bazel-rust-2-restructuring-tests.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/restructuring-tests.txt` exits 0 on this host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0
- [ ] Every test left out is recorded in a `docs/dev/todo/` file with the cause it failed for
- [ ] The PR's cargo CI is green
