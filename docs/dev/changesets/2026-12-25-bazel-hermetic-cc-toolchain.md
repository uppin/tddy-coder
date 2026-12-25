# Changeset: Hermetic Linux C/C++ toolchain and Bazel-delivered PipeWire/SPA

**Date**: 2026-12-25
**Status**: ✅ Wrapped (PR [#1369](https://github.com/uppin/tddy-coder/pull/1369))
**Type**: Feature (build infrastructure)
**Branch**: `feature/bazel-rust-3/hermetic-cc-toolchain` · **Base**: `master` (`25277ee5b`)

## Summary

- Registered [`mantasindrasius/bazel-cc-hermetic`](https://github.com/mantasindrasius/bazel-cc-hermetic) pinned to commit `b7d08c050f69ff80b3ee66dc7b5e1ef5fdaa93e2` (`integrity = "sha256-hDQg5gondQqJD+ZUJGBiWuhrS9GcLo41vf8nXaD6c0M="`) in `MODULE.bazel` (bumped `rules_cc` to `0.2.28`):
  - `linux-x86_64`: Chromium prebuilt Clang **24** (59 MB) + Chromium `debian_bullseye_amd64` sysroot (19 MB).
  - `linux-aarch64`: official LLVM **21.1.8** ARM64 + Chromium `debian_bullseye_arm64` sysroot (18 MB) (lazy per-host download).
  - macOS: no `cc.target` added; keeps detected Xcode/CLT toolchain (Apple frameworks, `-ObjC`).
- Locked Linux in `.bazelrc` with `common --enable_platform_specific_config` and `common:linux --repo_env=BAZEL_DO_NOT_DETECT_CPP_TOOLCHAIN=1`.
- Delivered PipeWire/SPA and related Linux libraries hermetically without host `pkg-config`:
  - `bazel/linux_sysroot.bzl` (`//bazel:linux_sysroot`): exposes `SYSROOT_DIR` and `SYSROOT_TRIPLET` from `bazel_cc_hermetic`'s pinned `debian_bullseye_{amd64,arm64}` sysroots (which already ship `libpipewire-0.3` `0.3.65`, `libspa-0.2`, `libxcb`, `libX11`, `libglib-2.0`, `libEGL`, `libgbm`, `libwayland-client`, `libwayland-server`, and glibc/libstdc++). Empty on macOS.
  - `bazel/libclang.bzl` (`//bazel:libclang`): downloads 13 pinned Debian Bullseye `.deb`s per Linux arch (`libclang1-11`, `libllvm11`, `libclang-common-11-dev`, and runtime closure), extracts them via pure stdlib Python (`ar` + `tarfile`, no host `dpkg-deb`), stages `flat_lib/libclang.so -> libclang-11.so.1`, and exposes `LIBCLANG_DIR` / `LIBCLANG_INCLUDE_DIR` for `bindgen`. Empty on macOS.
- Narrow Bazel-only crate patches (Cargo untouched; `#1342` base hunks taken verbatim from `master` `25277ee5b`):
  - `bazel/webrtc-sys-linux-cxx-driver.patch`: extends `#1342`'s `--driver-mode=g++` patch on Linux to remove the redundant host `pkg_config` loop (`add_gio_headers` already supplies bundled glib/gobject/gio headers); `MODULE.bazel` also sets `PKG_CONFIG`, `CUDA_HOME`, and `LK_JETSON_MMAPI_DIR` to `/nonexistent`.
  - `cxx` `additive_build_file_content` in `MODULE.bazel`: `features` `no_dotd_file` scoped to macOS only (`select()`); `srcs` set to `[]` on Linux so `webrtc-sys`'s `std::__Cr`-compiled `cxx.o` is the single `cxx` runtime (zero `ld.lld` duplicate symbols).
  - `bazel/khronos-egl-no-pkg-config.patch` and `bazel/wayland-sys-no-pkg-config.patch`: link by bare library name so `--sysroot` resolves `libEGL.so` / `libwayland-*.so` without emitting `-L /usr/lib/<triplet>`.
  - `bazel/libspa-sys-manifest-dir.patch`: replaces compile-time `env!("CARGO_MANIFEST_DIR")` with `"."` so `static_fns.c` finds `wrapper.h` in the build-script sandbox.
  - Dropped hunks already landed on `master` via `#1342` (`bazel/webrtc-sys-out-dir.patch`, `bazel/khronos-api-relative-paths.patch`, `DEP_CXXBRIDGE1_HEADER`, `cxx_runtime_sources`, and `--driver-mode=g++`).
- Recorded **Lesson 80** in `.agents/skills/migration-to-bazel/SKILL.md` and updated `docs/dev/guides/bazel.md` and `docs/ft/build/bazel.md`.

## Decisions

- **macOS toolchain:** kept on Xcode/CLT rather than declaring macOS `cc.target`s in `bazel_cc_hermetic` — preserves Apple frameworks and `-ObjC` with zero change to macOS builds.
- **Linux `x86_64` vs `aarch64` Clang:** Chromium's 59 MB Clang 24 for `linux-x86_64` (matches `bazel_cc_hermetic`'s `examples/clang`) and official LLVM 21.1.8 ARM64 for `linux-aarch64` (Chromium publishes no `Linux_arm64` clang). Lazy per-host resolution ensures x86_64 never downloads ARM64.
- **PipeWire/SPA/XCB/X11/GLib/EGL/GBM/Wayland source:** reused Chromium's pinned `debian_bullseye_{amd64,arm64}` sysroots (already downloaded for the toolchain) instead of adding a second source archive or host `pkg-config`.
- **`libclang` for `bindgen`:** pinned Debian Bullseye `libclang1-11` `.deb` closure (~40 MB total per arch, unpacked with pure Python stdlib) instead of the 1.8 GB LLVM archive.
- **No host `pkg-config`, no host dev libs, no host `dpkg-deb`:** verified on `udoo` (no `clang-21`, no `pipewire-dev`, no `libspa-dev`).

## Verification (on `udoo`, Linux x86_64, rebased onto `master` `25277ee5b`)

- `//packages/tddy-livekit:all` + `//packages/tddy-livekit-screen-capture:all` (natively from `master`, no borrowed `BUILD.bazel`) + `//tools/flat-dependencies:guard_test` + `//tools/flat-dependencies:lines_test` (using default `.bazelrc` with `common:linux --repo_env=BAZEL_DO_NOT_DETECT_CPP_TOOLCHAIN=1`): **10/10 PASSED** (`guard_test` fresh in 1.6s; others cached/passed).
- `readelf` (pre-rebase proof, same toolchain & sysroot): `bin-tddy-livekit-screen-capture` requires max **`GLIBC_2.25`** (Bullseye sysroot, not host Ubuntu 24.04 glibc 2.39); **0 host `/usr/lib` entries** across all `_bs.linksearchpaths`.
- **Negative control (`--incompatible_strict_action_env --action_env=PATH=/nonexistent`):** all 5 native build scripts (`libspa-sys`, `pipewire-sys`, `wayland-sys`, `khronos-egl`, `webrtc-sys`) **succeeded 5/5** (disk-cache hits from identical `linux-sandbox` execution).
