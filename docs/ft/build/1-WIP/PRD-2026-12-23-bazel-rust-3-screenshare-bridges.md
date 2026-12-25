# PRD: Bazel for the Rust crates, streak 3 — build tddy-screenshare and the remote display bridge crates

**Date**: 2026-12-23
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-3 4/10`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

Move `tddy-screenshare` and the 4 remote-display / screen-capture bridge crates (`tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`, `tddy-livekit-screen-capture`) onto Bazel, covering all 5 libraries, 4 binaries, unit tests, and 19 integration tests.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` (PRs #1292–#1304) and `#bazel-rust-2` (PRs #1306–#1338) put 116 workspace crates on
Bazel, leaving 20 crates behind LiveKit/webrtc (`webrtc-sys`'s prebuilt `libwebrtc`) and Tauri Desktop
(`packages/tddy-desktop/src-tauri`). Streak `#bazel-rust-3` moves all 20 remaining crates onto Bazel across 10
independently mergeable PRs in one linear stack (`stack libwebrtc-livekit`).

## Proposed changes

**Changing:** `tddy-screenshare`, `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`, `tddy-livekit-screen-capture` — moved onto Bazel via `tddy_rust_crate` (and any unblocked tests in already-on-Bazel
crates re-enabled).

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, `.cargo/config.toml`, CI
workflows, and the crates' Rust sources except where the changeset's Responsibility explicitly names a Bazel-required
adaptation (each kept cargo-green with its own cargo test).

## Impact analysis

- **Technical:** Bazel files (and any explicitly scoped Rust/script adaptations); a Bazel-only diff runs the full
  cargo CI (`scripts/ci-web-only.ts` fails closed), proving nothing in cargo broke.
- **Users / developers:** none unless they run Bazel (`scripts/bazel-acceptance.sh`).

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-23-bazel-rust-3-screenshare-bridges.md` (§ Green steps).

## Flat-dependency policy alignment (2026-12-25)

Re-planned against `#1357` (`cfc7ccc56c`, `docs/dev/guides/flat-dependencies.md`, no `bin_deps` and no per-target overrides):
- Splits `//packages/tddy-screenshare/api` (`interface` by name; added to `FLAT_DEPENDENCY_PACKAGES`).
- Moves the thin 26–47 line `src/main.rs` binaries of `tddy-rdp`, `tddy-vnc`, and `tddy-ios-emulator` (+ `bridge_binary.rs`) into `wiring` parts `packages/tddy-{rdp,vnc,ios-emulator}/whole/` (preserving binary names `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`), so the three protocol libraries depend solely on `//packages/tddy-screenshare/api` and reach **0 deep dependencies**.
- Deletes allowlist rows `P202`, `P222`, `P390` and their `MAY_STAY` lines in `guard_test.py`; clears `waits_for: "#1342"` on `P240` and `P241`.
- Adds `test //tools/flat-dependencies:guard_test` and `test //tools/flat-dependencies:lines_test` to the acceptance contract.

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/screenshare-bridges.txt` exits 0 on a macOS host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0 (no earlier list regressed)
- [ ] Every test left out is recorded in its crate's `docs/dev/todo/` file with the real cause it failed for
- [ ] The PR's cargo CI is green
- [ ] `scripts/flat-dependencies-check.sh` (`//tools/flat-dependencies:guard_test` and `:lines_test`) exits 0
