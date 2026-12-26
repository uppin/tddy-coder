# Build and test tddy-desktop with Bazel on Linux against a pinned WebKitGTK sysroot - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [desktop/tddy-desktop-tauri.md](../../desktop/tddy-desktop-tauri.md)
- [build/bazel.md](../../build/bazel.md)

## Summary

A second sysroot, assembled from pinned Ubuntu 22.04 packages, serves `tddy-desktop` alone. Its glibc 2.35 is the floor the desktop bundles already have, because CI builds them on ubuntu-22.04. The acceptance list says `build` and `test`.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `tddy-desktop` is the one crate Bazel cannot build on Linux: the Bullseye sysroot has no WebKitGTK 4.1 or libsoup 3, and Bullseye never will. Cargo builds it there against apt packages.

## Proposed Changes

### What's Changing

- `bazel/linux-desktop-packages.json`: the pinned Ubuntu 22.04 packages (URL, SHA-256) of the desktop sysroot, per architecture
- `bazel/linux_desktop_sysroot.bzl`: the module extension that assembles them
- the platform or transition that gives only `tddy-desktop` that sysroot
- the Linux half of `packages/tddy-desktop/src-tauri/BUILD.bazel`

### What's Staying the Same

- production mode, the embedded dashboard and the installers (desktop-bundle)
- the Bullseye sysroot of every other target: its glibc 2.31 floor does not move

## Impact Analysis

### Technical Impact

Today: Every desktop target is `@platforms//:incompatible` on Linux; the acceptance list says `macos-build` and `macos-test`. With the guard lifted, exactly three build scripts fail: javascriptcore-rs-sys, soup3-sys and webkit2gtk-sys.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Resolve the package closure of `libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev`, `libjavascriptcoregtk-4.1-dev` and `libgtk-3-dev` on Ubuntu 22.04 for amd64 and arm64, and record URL and SHA-256 for each.
2. Write the extension: unpack the packages into one sysroot and fix absolute links and `.pc` prefixes.
3. Register it as a second `cc.target` reached only through a constraint `tddy-desktop` sets; prove another binary's action keys are unchanged.
4. Point the GTK `-sys` crates' pkg-config at the sysroot; never at the host.
5. Drop the incompatibility `select`, turn the `macos-*` lines into `build` and `test`, and run them on a host with no WebKitGTK installed.
6. Run the desktop suites on Linux and fix what differs.
7. Delete `--skip_incompatible_explicit_targets` if nothing else needs it.

## Acceptance Criteria

- [ ] `bazel test` of the desktop targets passes on Ubuntu 24.04 with no GTK or WebKit package installed
- [ ] no other binary's glibc floor changes

## References

- Changeset: [2026-12-26-bazel-only-rust-desktop-linux.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-desktop-linux.md)
