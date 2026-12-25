# 2026-12-25 — Hermetic Linux C/C++ toolchain and Bazel-delivered PipeWire/SPA (`#1369`)

- Added `bazel_cc_hermetic` (`b7d08c050f69ff80b3ee66dc7b5e1ef5fdaa93e2`) for Linux (`linux-x86_64`: Chromium Clang 24 + `debian_bullseye_amd64`; `linux-aarch64`: LLVM 21.1.8 + `debian_bullseye_arm64`), locked with `common:linux --repo_env=BAZEL_DO_NOT_DETECT_CPP_TOOLCHAIN=1` in `.bazelrc`. macOS stays on Xcode/CLT.
- Added `bazel/linux_sysroot.bzl` (`//bazel:linux_sysroot`) delivering `libpipewire-0.3` (`0.3.65`), `libspa-0.2`, `libxcb`, `libX11`, `libglib-2.0`, `libEGL`, `libgbm`, and `libwayland-*` from the pinned Bullseye sysroots via `SYSTEM_DEPS_*_NO_PKG_CONFIG=1` (empty on macOS).
- Added `bazel/libclang.bzl` (`//bazel:libclang`) unpacking 13 pinned Debian Bullseye `.deb`s (`libclang1-11` + `libclang-common-11-dev` + runtime closure) with pure Python stdlib for `bindgen` (no host `dpkg-deb`; empty on macOS).
- Added Bazel-only patches for `webrtc-sys` (extending `#1342`'s `--driver-mode=g++` patch to drop host `pkg-config`), `khronos-egl`, `wayland-sys`, and `libspa-sys`, and scoped `cxx_cc`'s `no_dotd_file` to macOS / `srcs` to non-Linux via `select()`.
- Made `freetype-sys` and `libz-sys` use their bundled C builds and `yeslogic-fontconfig-sys` link `fontconfig` from the sysroot (`bazel/yeslogic-fontconfig-sys-no-pkg-config.patch`), so `//packages/tddy-e2e` (`font-kit`) needs no host FreeType/Fontconfig/zlib either.
- Verified on `master` `aa783e70e`: `tddy-livekit:all` (5/5), `tddy-livekit-screen-capture:all` (3/3), `guard_test`, `lines_test`; all 11 Linux-reached native build scripts build with `--action_env=PATH=/nonexistent --action_env=PKG_CONFIG_PATH=`; linked binaries need at most `GLIBC_2.25`.
- Deferred the WebKitGTK/Tauri stack (`tddy-desktop`) to `#1348`: `docs/dev/todo/2026-12-25-bazel-linux-webkitgtk-hermetic.md`.
- Recorded **Lesson 80** in `.agents/skills/migration-to-bazel/SKILL.md`.
