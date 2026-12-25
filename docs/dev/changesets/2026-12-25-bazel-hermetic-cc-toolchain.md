# Changeset: Hermetic Linux C/C++ toolchain and Bazel-delivered PipeWire/SPA

**Date**: 2026-12-25
**Status**: ✅ Wrapped (PR [#1369](https://github.com/uppin/tddy-coder/pull/1369))
**Type**: Feature (build infrastructure)
**Branch**: `feature/bazel-rust-3/hermetic-cc-toolchain` · **Base**: `master` (`aa783e70e`)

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
  - `freetype-sys` (`PKG_CONFIG=/nonexistent`) and `libz-sys` (`LIBZ_SYS_STATIC=1`, `PKG_CONFIG=/nonexistent`) are forced onto their bundled C builds; `bazel/yeslogic-fontconfig-sys-no-pkg-config.patch` links `fontconfig` by bare name on Linux so `--sysroot` resolves `libfontconfig.so` (these three are reached by `tddy-e2e` through `font-kit`).
  - Dropped hunks already landed on `master` via `#1342` (`bazel/webrtc-sys-out-dir.patch`, `bazel/khronos-api-relative-paths.patch`, `DEP_CXXBRIDGE1_HEADER`, `cxx_runtime_sources`, and `--driver-mode=g++`).
- Recorded the deferred WebKitGTK/Tauri stack (18 `*-sys` crates reached only by `tddy-desktop`) in `docs/dev/todo/2026-12-25-bazel-linux-webkitgtk-hermetic.md`, left to `#1348`.
- Recorded **Lesson 80** in `.agents/skills/migration-to-bazel/SKILL.md` and updated `docs/dev/guides/bazel.md` and `docs/ft/build/bazel.md`.

## Decisions

- **macOS toolchain:** kept on Xcode/CLT rather than declaring macOS `cc.target`s in `bazel_cc_hermetic` — preserves Apple frameworks and `-ObjC` with zero change to macOS builds.
- **Linux `x86_64` vs `aarch64` Clang:** Chromium's 59 MB Clang 24 for `linux-x86_64` (matches `bazel_cc_hermetic`'s `examples/clang`) and official LLVM 21.1.8 ARM64 for `linux-aarch64` (Chromium publishes no `Linux_arm64` clang). Lazy per-host resolution ensures x86_64 never downloads ARM64.
- **PipeWire/SPA/XCB/X11/GLib/EGL/GBM/Wayland source:** reused Chromium's pinned `debian_bullseye_{amd64,arm64}` sysroots (already downloaded for the toolchain) instead of adding a second source archive or host `pkg-config`.
- **`libclang` for `bindgen`:** pinned Debian Bullseye `libclang1-11` `.deb` closure (~40 MB total per arch, unpacked with pure Python stdlib) instead of the 1.8 GB LLVM archive.
- **No host `pkg-config`, no host dev libs, no host `dpkg-deb`:** verified on `udoo` (no `clang-21`, no `pipewire-dev`, no `libspa-dev`); re-verified on a second Linux x86_64 host after the rebase onto `aa783e70e`.
- **WebKitGTK/Tauri stays on the host:** the Bullseye sysroot lacks `webkit2gtk-4.1`, `libsoup-3.0` and `javascriptcoregtk-4.1`, and `tddy-desktop` is not on Bazel yet; deferred to `#1348` with a TODO rather than widened into this PR.

### Native build-script sweep (Linux)

| Crate | How it is delivered now | Patch / annotation | Verified by |
|---|---|---|---|
| `webrtc-sys` | prebuilt libwebrtc + hermetic Clang, no host `pkg-config`/CUDA | `webrtc-sys-linux-cxx-driver.patch`; `PKG_CONFIG`/`CUDA_HOME`/`LK_JETSON_MMAPI_DIR=/nonexistent` | `tddy-livekit:all` 5/5; negative control |
| `libspa-sys` | Bullseye sysroot headers/libs, `libclang` from pinned `.deb`s | `libspa-sys-manifest-dir.patch`; `SYSTEM_DEPS_*_NO_PKG_CONFIG=1`, `//bazel:libclang` | `screen-capture:all` 3/3; negative control |
| `pipewire-sys` | Bullseye sysroot (`libpipewire-0.3` 0.3.65) | `SYSTEM_DEPS_*_NO_PKG_CONFIG=1`, `//bazel:libclang` | `screen-capture:all`; negative control |
| `wayland-sys` | bare-name link against the sysroot | `wayland-sys-no-pkg-config.patch` | `screen-capture:all`; negative control |
| `khronos-egl` | bare-name link against the sysroot | `khronos-egl-no-pkg-config.patch` | `screen-capture:all`; negative control |
| `yeslogic-fontconfig-sys` | bare-name link against the sysroot (`libfontconfig.so`) | `yeslogic-fontconfig-sys-no-pkg-config.patch`; `PKG_CONFIG=/nonexistent` | `tddy-e2e:all` build; negative control |
| `freetype-sys` | bundled C sources | `PKG_CONFIG=/nonexistent` | `tddy-e2e:all` build; negative control |
| `libz-sys` | bundled zlib | `LIBZ_SYS_STATIC=1`, `PKG_CONFIG=/nonexistent` | `tddy-e2e:all` build; negative control |
| `libsqlite3-sys` | bundled SQLite (crate feature) | none needed | negative control |
| `onig_sys` | bundled Oniguruma | none needed | negative control |
| `zstd-sys` | bundled zstd | none needed | negative control |

## Verification (on a Linux x86_64 host, rebased onto `master` `aa783e70e`)

- `bazel test //packages/tddy-livekit:all //packages/tddy-livekit-screen-capture:all //tools/flat-dependencies:guard_test //tools/flat-dependencies:lines_test`: **10/10 passed** (`tddy-livekit` 5, `tddy-livekit-screen-capture` 3, `guard_test`, `lines_test`).
- **Negative control** — each crate's `_bs` build script and library built with `--incompatible_strict_action_env --action_env=PATH=/nonexistent --action_env=PKG_CONFIG_PATH=` (the changed action environment re-ran every build script, none was a cache hit): **11/11 succeeded** (`freetype-sys`, `yeslogic-fontconfig-sys`, `libz-sys`, `libsqlite3-sys`, `onig_sys`, `zstd-sys`, `libspa-sys`, `pipewire-sys`, `wayland-sys`, `khronos-egl`, `webrtc-sys`).
- `bazel build //packages/tddy-e2e:all`: **28 targets built**, using `#1344`'s `packages/tddy-e2e/BUILD.bazel` copied in uncommitted (minus its `//:e2e-root-files` test data, which `#1344` adds); `tddy-e2e` has no `BUILD.bazel` on `master` and its tests belong to `#1344`.
- `readelf -V`: `bin-tddy-livekit-screen-capture`, `tddy-livekit`'s `test-signal_tls` and all 25 `tddy-e2e` ELF binaries require at most **`GLIBC_2.25`** (the Bullseye sysroot's `libc.so.6` defines up to `GLIBC_2.30`); **0 of 232** `_bs.linksearchpaths` / `_bs.flags` files name a host `/usr/lib`.
