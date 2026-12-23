# PRD: Bazel for the Rust crates, streak 3 — build tddy-daemon with Bazel

**Date**: 2026-12-23
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-3 9/10`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

Move `tddy-daemon` (lib + `bin-tddy-daemon`, 45 workspace deps, 11 dev-deps, 48 integration tests + unit tests, leaving only the 7 Docker LiveKit container tests excluded) onto Bazel, and re-enable `tddy-model-registry`'s remaining tests (`model_registry_service_acceptance.rs` + unit tests, closing its TODO). After this node every non-Tauri Rust crate in the workspace is on Bazel.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` (PRs #1292–#1304) and `#bazel-rust-2` (PRs #1306–#1338) put 116 workspace crates on
Bazel, leaving 20 crates behind LiveKit/webrtc (`webrtc-sys`'s prebuilt `libwebrtc`) and Tauri Desktop
(`packages/tddy-desktop/src-tauri`). Streak `#bazel-rust-3` moves all 20 remaining crates onto Bazel across 10
independently mergeable PRs in one linear stack (`stack libwebrtc-livekit`).

## Proposed changes

**Changing:** `tddy-daemon` — moved onto Bazel via `tddy_rust_crate` (and any unblocked tests in already-on-Bazel
crates re-enabled).

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, `.cargo/config.toml`, CI
workflows, and the crates' Rust sources except where the changeset's Responsibility explicitly names a Bazel-required
adaptation (each kept cargo-green with its own cargo test).

## Impact analysis

- **Technical:** Bazel files (and any explicitly scoped Rust/script adaptations); a Bazel-only diff runs the full
  cargo CI (`scripts/ci-web-only.ts` fails closed), proving nothing in cargo broke.
- **Users / developers:** none unless they run Bazel (`scripts/bazel-acceptance.sh`).

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-23-bazel-rust-3-daemon.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/daemon.txt` exits 0 on a macOS host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0 (no earlier list regressed)
- [ ] Every test left out is recorded in its crate's `docs/dev/todo/` file with the real cause it failed for
- [ ] The PR's cargo CI is green
