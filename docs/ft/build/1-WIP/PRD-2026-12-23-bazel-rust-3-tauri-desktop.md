# PRD: Bazel for the Rust crates, streak 3 — build tddy-desktop with Bazel and finish the workspace migration

**Date**: 2026-12-23
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-3 10/10`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

Move `tddy-desktop` (`packages/tddy-desktop/src-tauri`, lib + `bin-tddy-desktop`, unit tests + 3 integration tests) onto Bazel in dev mode (no `tddy-web/dist` required; `tauri build` packaging/signing stays on cargo), adapt `packages/tddy-desktop/src-tauri/build.rs` with a cargo-neutral Bazel `OUT_DIR`/ACL staging helper pinned by a cargo test, generalize root `BUILD.bazel` for nested crate paths and empty `_OFF_BAZEL` (all 136 Rust workspace crates on Bazel), and close all three native-SDK cause TODOs.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` (PRs #1292–#1304) and `#bazel-rust-2` (PRs #1306–#1338) put 116 workspace crates on
Bazel, leaving 20 crates behind LiveKit/webrtc (`webrtc-sys`'s prebuilt `libwebrtc`) and Tauri Desktop
(`packages/tddy-desktop/src-tauri`). Streak `#bazel-rust-3` moves all 20 remaining crates onto Bazel across 10
independently mergeable PRs in one linear stack (`stack libwebrtc-livekit`).

## Proposed changes

**Changing:** `tddy-desktop` — moved onto Bazel via `tddy_rust_crate` (and any unblocked tests in already-on-Bazel
crates re-enabled).

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, `.cargo/config.toml`, CI
workflows, and the crates' Rust sources except where the changeset's Responsibility explicitly names a Bazel-required
adaptation (each kept cargo-green with its own cargo test).

## Impact analysis

- **Technical:** Bazel files (and any explicitly scoped Rust/script adaptations); a Bazel-only diff runs the full
  cargo CI (`scripts/ci-web-only.ts` fails closed), proving nothing in cargo broke.
- **Users / developers:** none unless they run Bazel (`scripts/bazel-acceptance.sh`).

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-23-bazel-rust-3-tauri-desktop.md` (§ Green steps).

## Flat-dependency policy alignment (2026-12-25)

Re-planned against `#1357` (`cfc7ccc56c`, `docs/dev/guides/flat-dependencies.md`):
- Moves the final workspace crate (`tddy-desktop`, `wiring`, `packages/tddy-desktop/src-tauri`) onto Bazel and into `FLAT_DEPENDENCY_PACKAGES`, bringing `_OFF_BAZEL` to **0** and `waits_for` rows to **0** so `//tools/flat-dependencies:guard_test` checks 100% of the Rust workspace live.
- Adds `test //tools/flat-dependencies:guard_test` and `test //tools/flat-dependencies:lines_test` to the acceptance contract.

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/tauri-desktop.txt` exits 0 on a macOS host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0 (no earlier list regressed)
- [ ] Every test left out is recorded in its crate's `docs/dev/todo/` file with the real cause it failed for
- [ ] The PR's cargo CI is green
- [ ] `scripts/flat-dependencies-check.sh` (`//tools/flat-dependencies:guard_test` and `:lines_test`) exits 0
