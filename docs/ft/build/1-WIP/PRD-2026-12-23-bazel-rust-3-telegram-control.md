# PRD: Bazel for the Rust crates, streak 3 — build tddy-telegram-control with Bazel

**Date**: 2026-12-23
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-3 8/10`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

Move `tddy-telegram-control` (12 workspace deps, 7 dev-deps, 26 integration tests + unit tests) onto Bazel, converting any `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), ...))` in its tests to relative paths (Lesson 32).

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` (PRs #1292–#1304) and `#bazel-rust-2` (PRs #1306–#1338) put 116 workspace crates on
Bazel, leaving 20 crates behind LiveKit/webrtc (`webrtc-sys`'s prebuilt `libwebrtc`) and Tauri Desktop
(`packages/tddy-desktop/src-tauri`). Streak `#bazel-rust-3` moves all 20 remaining crates onto Bazel across 10
independently mergeable PRs in one linear stack (`stack libwebrtc-livekit`).

## Proposed changes

**Changing:** `tddy-telegram-control` — moved onto Bazel via `tddy_rust_crate` (and any unblocked tests in already-on-Bazel
crates re-enabled).

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, `.cargo/config.toml`, CI
workflows, and the crates' Rust sources except where the changeset's Responsibility explicitly names a Bazel-required
adaptation (each kept cargo-green with its own cargo test).

## Impact analysis

- **Technical:** Bazel files (and any explicitly scoped Rust/script adaptations); a Bazel-only diff runs the full
  cargo CI (`scripts/ci-web-only.ts` fails closed), proving nothing in cargo broke.
- **Users / developers:** none unless they run Bazel (`scripts/bazel-acceptance.sh`).

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-23-bazel-rust-3-telegram-control.md` (§ Green steps).

## Flat-dependency policy alignment (2026-12-25)

Re-planned against `#1357` (`cfc7ccc56c`, `docs/dev/guides/flat-dependencies.md`):
- Splits pure contracts into `//packages/tddy-telegram/api` and `//packages/tddy-telegram-control/api` (`FLAT_DEPENDENCY_PACKAGES`), keeping stateful coordinators out of `:api` per Planning Rule 8 (leaving `P360` clean until a future wiring refactor).
- Removes the hidden `deep_module` → `wiring` `test_bins` edge to `tddy-tools-cli` by using a stub executable in `tests/telegram_start_agent_from_spec.rs`.
- Clears the final 12 `waits_for: "#1346"` rows (`P352`–`P360`, `T40`–`T42`), bringing `waits_for` rows across the workspace to **0**.
- Adds `test //tools/flat-dependencies:guard_test` and `test //tools/flat-dependencies:lines_test` to the acceptance contract.

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/telegram-control.txt` exits 0 on a macOS host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0 (no earlier list regressed)
- [ ] Every test left out is recorded in its crate's `docs/dev/todo/` file with the real cause it failed for
- [ ] The PR's cargo CI is green
- [ ] `scripts/flat-dependencies-check.sh` (`//tools/flat-dependencies:guard_test` and `:lines_test`) exits 0
