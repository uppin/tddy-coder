# 2026-12-26 — Bazel builds and tests `tddy-desktop` on Linux, against a sysroot of its own

**Type:** Architecture
**PR:** [#1400](https://github.com/uppin/tddy-coder/pull/1400) · **Branch:** `feature/bazel-only-rust/desktop-linux`
(`#bazel-only-rust` 3/16)

## Summary

`tddy-desktop` was the one crate Bazel could not build on Linux: the Debian Bullseye sysroot every target builds
against has no WebKitGTK 4.1 or libsoup 3. It builds and tests there now, against a second sysroot assembled from
348 pinned Ubuntu 22.04 packages per architecture, whose glibc 2.35 is the floor the desktop bundles already have.
Every other binary keeps Bullseye and its 2.31 floor.

## Technical changes

- **`bazel/linux-desktop-packages.json`** (URL and SHA-256 per package, at one `snapshot.ubuntu.com` moment) and
  **`scripts/linux-desktop-packages.ts`**, which regenerates it.
- **`bazel/linux_desktop_sysroot.bzl`** with its prune script: one repository per architecture, put into
  `bazel_cc_hermetic`'s `cc.archive` with `override_repo`.
- **A second `cc.target` per architecture** behind the constraint `//bazel:ubuntu_desktop_sysroot`, and a test
  toolchain so that the host runs what was built for that platform.
- **`tddy_rust_crate(platform = …)`** transitions `tddy-desktop`'s binary and tests; the macro's
  `target_compatible_with`, which only the desktop used, is gone. The GTK and WebKit build scripts run the sysroot's
  own `pkgconf`. `bazel_skylib` is a direct `bazel_dep`.
- **`.bazelrc`:** the `ci` config no longer skips incompatible targets.
- **The macOS build of the same targets** had two breakages no job could see: `tddy-fs` missing from the
  `BUILD.bazel`, and a staged manifest with no workspace above it. Both are fixed, and verified on Linux only.

## Cost

On 4 CPUs and 16 GB, `--jobs=4`, no disk cache: the default sysroot's closure (`tddy-daemon`'s binary) takes 15.4 min
and 3.8 GB of output from empty caches, and the desktop targets with their tests add 13.1 min and 3.9 GB.

## Docs

[bazel.md § The desktop sysroot](../guides/bazel.md#the-desktop-sysroot), [docs/ft/build/bazel.md](../../ft/build/bazel.md),
[docs/ft/desktop/tddy-desktop-tauri.md](../../ft/desktop/tddy-desktop-tauri.md),
[ci.md § Bazel check](../guides/ci.md#bazel-check).

## Backlog

Resolved: *Bazel builds `tddy-desktop` on macOS only* (`2026-12-25-bazel-linux-webkitgtk-hermetic`), by a third route
it did not list: a desktop-only sysroot, not a newer one for everything and not WebKit built from source. Added: the
acceptance runner's `macos-build` / `macos-test` directives have no user
(`2026-12-26-macos-acceptance-directives-have-no-user`).
