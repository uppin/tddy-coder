# 2026-12-25 — tddy-desktop is not built by Bazel on Linux: no WebKitGTK 4.1 for the Bullseye sysroot

**Category:** Future enhancement
**Source:** PR `#1369` (`feature/bazel-rust-3/hermetic-cc-toolchain`) deferred it to `#1348`; `#1348`
(`#bazel-rust-3` 10/12, `feature/bazel-rust-3/tauri-desktop`) decided it and rewrote this file.

## What is the case now

`//packages/tddy-desktop/src-tauri` is on Bazel and every target but its Cargo file group is
**incompatible on Linux** (`target_compatible_with`, an `@platforms//:incompatible` `select` in its
`BUILD.bazel`): a Linux `bazel build //...` skips them, and `scripts/bazel-acceptance.sh` names the
`macos-build` / `macos-test` lines of `bazel/acceptance/tauri-desktop.txt` and does not build them there.
On Linux `tddy-desktop` is built by cargo, which stays the build of record, against the host's
`libwebkit2gtk-4.1-dev` (CI's `desktop` jobs install it with apt).

## Why it was not delivered through Bazel

`#1369` delivered PipeWire, SPA, GLib, X11 and the rest from Chromium's pinned `debian_bullseye_{amd64,arm64}`
sysroot. The same route does not exist for the WebKit stack:

- **The sysroot does not carry it, and Bullseye cannot.** `webkit2gtk-4.1`, `libsoup-3.0` and
  `javascriptcoregtk-4.1` are not in Debian Bullseye or bullseye-backports
  (`packages.debian.org/bullseye/libwebkit2gtk-4.1-dev`: "Package not available in this suite"; the
  4.1 API is the libsoup 3 one, and libsoup 3 is not in Bullseye).
- **The nearest Debian that has them does not fit the sysroot.** Bookworm's `libwebkit2gtk-4.1-0`
  depends on `libc6 (>= 2.35)`, `libglib2.0-0 (>= 2.70.0)` and `libstdc++6 (>= 12)`; the Bullseye
  sysroot has glibc 2.31 and GLib 2.66. Bookworm's libraries in it would link against symbols the
  sysroot's glibc does not define.
- **Host-linking is the failure `#1369` removed elsewhere.** The gtk-rs/webkit `-sys` crates probe host
  `pkg-config`, which emits `-L /usr/lib/<triplet>`, and `ld.lld` then mixes the host's glibc with the
  sysroot's `Scrt1.o` (`MODULE.bazel`, the `khronos-egl` annotation).
- **Measured** (`#1348`, Ubuntu 24.04 x86_64, no WebKitGTK installed) with the Linux guard lifted:
  `bazel build //packages/tddy-desktop/src-tauri:tddy-desktop-build-script` gets past `tddy-desktop`'s
  own staging and fails in exactly three build scripts, `javascriptcore-rs-sys-1.1.1`, `soup3-sys-0.5.0`
  and `webkit2gtk-sys-2.0.2` (`The system library 'javascriptcoregtk-4.1' required by crate
  'javascriptcore-rs-sys' was not found`); the GTK 3 stack's scripts resolved through the host's
  `pkg-config`, which is the host-linking above.

## What would close it

One of:

1. **A newer pinned sysroot for the Linux toolchain**: Debian bookworm or trixie (glibc >= 2.35,
   GLib >= 2.70), carrying, or extended with pinned `.deb`s of, `libwebkit2gtk-4.1-dev`,
   `libsoup-3.0-dev` and `libjavascriptcoregtk-4.1-dev` with their closure, plus
   `SYSTEM_DEPS_<LIB>_NO_PKG_CONFIG=1` annotations against `//bazel:linux_sysroot` for the `system-deps`
   crates below and patches for the four that call `pkg-config` directly. That moves the whole
   workspace's Linux sysroot, so it re-verifies the webrtc graph `#1369` built against Bullseye.
2. **WebKitGTK built from source under Bazel** against the Bullseye sysroot, with libsoup 3 and
   JavaScriptCore: a pinned source archive and a CMake/Meson rule, the way `#bazel-rust-2` built cmake.
   That is a large native build (WebKit alone takes hours), cached once per host.

Either way, a test that opens a window also needs a WebKitGTK runtime on the host that runs it. Then drop
the `select` from `packages/tddy-desktop/src-tauri/BUILD.bazel`, turn the `macos-*` lines of
`bazel/acceptance/tauri-desktop.txt` back into `build` / `test`, and delete this file.

The crates the Linux build reaches, all only through `packages/tddy-desktop`:

- `system-deps`: `atk-sys-0.18.2`, `cairo-sys-rs-0.18.2`, `gdk-pixbuf-sys-0.18.0`, `gdk-sys-0.18.2`,
  `gdkwayland-sys-0.18.2`, `gdkx11-sys-0.18.2`, `gio-sys-0.18.1`, `glib-sys-0.18.1`,
  `gobject-sys-0.18.0`, `gtk-sys-0.18.2`, `javascriptcore-rs-sys-1.1.1`, `pango-sys-0.18.0`,
  `soup3-sys-0.5.0`, `webkit2gtk-sys-2.0.2`
- `pkg-config` directly: `gtk-0.18.2`, `libdbus-sys-0.2.7`, `x11-2.21.0`, `x11-dl-2.21.0`
