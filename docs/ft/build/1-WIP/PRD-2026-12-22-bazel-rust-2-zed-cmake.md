# PRD: Bazel for the Rust crates, streak 2 — build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app

**Date**: 2026-12-22
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-2 19/19`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

`wasmtime-c-api-impl`'s build script runs `cmake`; nix provides cmake (`flake.nix`), so by the migration's rule it comes through Bazel: `rules_foreign_cc`'s prebuilt cmake toolchain, handed to that build script by a `crate.annotation` (`build_script_tools`, `CMAKE`/`PATH`). Then `tddy-zed-extensions`, `tddy-index-daemon` (codegen script), `tddy-lsp-executor`, `tddy-tools` and `tddy-sandbox-app`. Also records the native-SDK backlog this streak leaves (LiveKit/webrtc, Tauri) in one TODO naming what releases it.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` put 55 crates on Bazel; this streak takes the crates behind `tddy-service` and the
tests streak 1 left out, one cause per PR.

## Proposed changes

**Changing:** `tddy-zed-extensions`, `tddy-index-daemon`, `tddy-lsp-executor`, `tddy-tools`, `tddy-sandbox-app` — gain Bazel targets (library / binary + test targets).

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, CI workflows, and the crates'
Rust sources except where the changeset's Responsibility names a Bazel-required change (each kept cargo-green).

## Impact analysis

- **Technical:** Bazel files (and the named Rust changes); a Bazel-only diff runs the full cargo CI
  (`ci-web-only.ts` fails closed), which is the proof nothing in cargo broke.
- **Users / developers:** none unless they run Bazel.

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-22-bazel-rust-2-zed-cmake.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/zed-cmake.txt` exits 0 on this host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0
- [ ] Every test left out is recorded in a `docs/dev/todo/` file with the cause it failed for
- [ ] The PR's cargo CI is green
