# PRD: Bazel for the Rust crates, streak 2 — build tddy-workflow-recipes with Bazel, checking its generated files instead of rewriting them

**Date**: 2026-12-22
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-2 10/19`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

`tddy-workflow-recipes/build.rs` validates `generated/` and rewrites `schema-manifest.json` and `generated/*.rs` in the source tree. Under Bazel the library compiles the committed files and a check target regenerates them into the output tree and diffs them against the committed copies, so drift still fails a test. cargo keeps today's behaviour. It also re-enables `tddy-service`'s in-crate tests and `tddy-tui-testkit`'s `virtual_tui.rs`, which waited on this crate.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` put 55 crates on Bazel; this streak takes the crates behind `tddy-service` and the
tests streak 1 left out, one cause per PR.

## Proposed changes

**Changing:** `tddy-workflow-recipes` — gain Bazel targets (library / binary + test targets).

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, CI workflows, and the crates'
Rust sources except where the changeset's Responsibility names a Bazel-required change (each kept cargo-green).

## Impact analysis

- **Technical:** Bazel files (and the named Rust changes); a Bazel-only diff runs the full cargo CI
  (`ci-web-only.ts` fails closed), which is the proof nothing in cargo broke.
- **Users / developers:** none unless they run Bazel.

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-22-bazel-rust-2-workflow-recipes.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/workflow-recipes.txt` exits 0 on this host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0
- [ ] Every test left out is recorded in a `docs/dev/todo/` file with the cause it failed for
- [ ] The PR's cargo CI is green
