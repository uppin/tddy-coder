# 2026-12-25 — Bazel for the Rust crates, streak 3 (4/12): screenshare `:api` split, bridge crates, and `whole/` wiring parts

**Type:** Feature (build infrastructure)
**PR:** [#1342](https://github.com/uppin/tddy-coder/pull/1342) · **Branch:** `feature/bazel-rust-3/screenshare-bridges`
**Snapshot mode:** full

## Summary

Moved `tddy-screenshare` (with its new `//packages/tddy-screenshare/api` interface), `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`, and `tddy-livekit-screen-capture` onto Bazel (`_OFF_BAZEL` → `_ON_BAZEL`), extracted the three thin bridge binaries into `wiring` parts `packages/tddy-{rdp,vnc,ios-emulator}/whole/` preserving binary names, and cut flat-dependency allowlist rows `P202`, `P222`, and `P390` (dropping all three bridge libraries to 0 deep dependencies).

## Technical changes

- **Shared Bazel infrastructure (isolated in the first green commit for easy stack movement/drop once `#1362` lands):**
  - `MODULE.bazel`: adopted `#1362`'s `95d14a8c2` `webrtc-sys` + `cxx` annotation hunk (bare `$(execpath @crates__cxx-1.0.194//:include/cxx.h)` for `DEP_CXXBRIDGE1_HEADER` and `cxx_runtime_sources`), adopted `#1362`'s `962a73f31` `bazel/webrtc-sys-linux-cxx-driver.patch` (`--driver-mode=g++` for Linux `.so.init.c` shims), and added a `crate.annotation` for `khronos_api`.
  - `bazel/webrtc-sys-out-dir.patch`: sets `CARGO_TARGET_DIR` to `$OUT_DIR/cxx-target` before `cxx_build::bridges` so `linux-sandbox`'s read-only `scratch` input directory does not fail with `os error 30`, and removes `cxx-target` alongside the dangling symlinks.
  - `bazel/webrtc-sys-linux-cxx-driver.patch` (+ `bazel/BUILD.bazel` export): adds `--driver-mode=g++` to `webrtc-sys`'s Linux branch (from `#1362` `962a73f31`).
  - `bazel/khronos-api-relative-paths.patch` (+ `bazel/BUILD.bazel` export): patches `khronos_api-3.1.0/build.rs` (pulled in by `xcap` on Linux) to emit `concat!(env!("CARGO_MANIFEST_DIR"), "/api_webgl/extensions/<ext>/extension.xml")` instead of build-script sandbox absolute paths.
  - `bazel/rust.bzl`: added optional `proc_macro_crates = []` to `tddy_rust_api` (for `async-trait`) and `"THIRD_PARTY_NOTICES"` to `_NOT_PACKAGE_FILES` (preventing `guard.py` from mistaking an extensionless notice file in `compile_data` for a second library target).
- **`//packages/tddy-screenshare/api` (`interface`) & `//packages/tddy-screenshare` (`deep_module`, `has_api = True`):**
  - Created `packages/tddy-screenshare/api/{BUILD.bazel,lib.rs,mod.rs}` exporting `ScreenSharingClient`, `ConnectTarget`, `Credentials`, `char_to_keysym`, and the `tddy-daemon-extensions` readiness/inspect vocabulary (`deps = ["//packages/tddy-daemon-extensions"]`, `crates = ["anyhow"]`, `proc_macro_crates = ["async-trait"]`).
  - Wired `#[cfg(not(tddy_bazel_api))] #[path = "../api/mod.rs"] pub mod api;` / `#[cfg(tddy_bazel_api)] pub use tddy_screenshare_api::api;` in `packages/tddy-screenshare/src/lib.rs`, preserving root re-exports for Cargo and wiring callers.
- **Three `whole/` wiring parts & zero-deep-dep bridge libraries:**
  - Moved `src/main.rs` of `tddy-rdp`, `tddy-vnc`, and `tddy-ios-emulator` (plus `packages/tddy-ios-emulator/tests/bridge_binary.rs`) into `packages/tddy-{rdp,vnc,ios-emulator}/whole/` (Cargo packages `tddy-{rdp,vnc,ios-emulator}-whole`, `class = "wiring"`, `[[bin]]` names unchanged: `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`).
  - Pointed `packages/tddy-{rdp,vnc,ios-emulator}/BUILD.bazel` solely at `//packages/tddy-screenshare/api:api` (0 deep deps) with dual Cargo/Bazel `#[cfg(tddy_bazel_api)]` imports (`#![allow(unexpected_cfgs)]`).
  - Registered the 3 `whole/` parts in root `Cargo.toml`, `Cargo.lock`, root `BUILD.bazel` (`workspace-cargo-files`, `FLAT_DEPENDENCY_PACKAGES`), `tools/flat-dependencies/crates.json`, `packages/tddy-daemon-extensions/tests/livekit_is_a_satellite.rs`, `./release` (`-p tddy-ios-emulator-whole`), and `scripts/dev-runtime-binaries.sh`.
- **Flat-dependency allowlist:** deleted `P202`, `P222`, and `P390` from `tools/flat-dependencies/allowlist.json` and `MAY_STAY` in `tools/flat-dependencies/guard_test.py` (`667 → 664` rows; `597 → 594` P, `70` T); cleared `waits_for: "#1342"` on `P240` and `P241`.
- **`tddy-livekit-screen-capture` (`wiring`):** added `packages/tddy-livekit-screen-capture/BUILD.bazel` (`bins`, `deps = ["//packages/tddy-fs", "//packages/tddy-livekit"]`, `dev_deps = ["//packages/tddy-fs-testing"]`, `test_bins`).

## Metrics (before → after, `tools/flat-dependencies/lines.py`)

| Target | Production lines | Test lines | Treatment |
|---|---|---|---|
| `packages/tddy-screenshare` | 596 → 551 (+ `:api` 59) | 145 → 145 (+ `:api` 0) | none |
| `packages/tddy-livekit-screen-capture` | 528 → 528 | 105 → 105 | none |
| `packages/tddy-rdp` | 438 → 427 (+ `whole` 16) | 770 → 786 (+ `whole` 0) | none |
| `packages/tddy-vnc` | 1,164 → 1,152 (+ `whole` 16) | 1,414 → 1,429 (+ `whole` 0) | none |
| `packages/tddy-ios-emulator` | 1,357 → 1,328 (+ `whole` 34) | 894 → 850 (+ `whole` 54) | none |

## Verification

- **Linux host Bazel (`mantas-udoo-ros`, `linux-sandbox`):**
  - `//packages/tddy-screenshare/api:api`, `//packages/tddy-rdp:all` (5/5 tests), `//packages/tddy-vnc:all` (5/5 tests), `//packages/tddy-ios-emulator:all` (8/8 tests), `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite`, and `//tools/flat-dependencies:lines_test` passed **20/20 parallel sandboxed runs (400/400, 0 flakes)**.
  - `@@rules_rust++crate+crates__khronos_api-3.1.0//:khronos_api` compiled cleanly (`1.7s`).
  - `//tools/flat-dependencies:guard_test`: 0 violations from any `#1342` crate (only pre-existing `#1358` test-support rows on base `3900bd39b`).
  - `bazel query` diff of all 24 `rust_test` targets across the 9 packages against `bazel/acceptance/screenshare-bridges.txt`: exact 0-line diff.
  - Bazel toolchain `rustfmt --edition 2021 --check` across all modified/new `.rs` files: 0 diffs.
  - File length gate: 0 touched files ≥ 500 production lines (`packages/tddy-rdp/src/rdp_client.rs` kept at 499 → 499).
  - **Linux host note:** `udoo` lacks host `clang-21` (only `gcc 13.3` + `llvm-15/18/20`) and `libpipewire-0.3-dev`/`libspa-0.2-dev`, so the 5 targets linking `tddy-livekit` (`webrtc-sys`) or `xcap` (`libspa-sys`) (`tddy-screenshare`, `tddy-{rdp,vnc,ios-emulator}/whole`, `tddy-livekit-screen-capture`) stop on those host prerequisites here after passing `cxx-build` and `khronos_api`; full Linux Bazel verification runs on CI (`#1362` Ubuntu 24.04 + `clang-21` + `libpipewire-0.3-dev`) and macOS.
- **Backlog & docs:** narrowed `docs/dev/todo/2026-12-22-bazel-livekit-webrtc.md` and `docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md` (`n10` retains final deletion); updated `docs/ft/build/bazel.md`, `docs/dev/guides/bazel.md`, `packages/tddy-screenshare/docs/client-and-bridge.md`, `packages/tddy-ios-emulator/docs/architecture.md`; recorded Lesson 73 in `.agents/skills/migration-to-bazel/SKILL.md`.
