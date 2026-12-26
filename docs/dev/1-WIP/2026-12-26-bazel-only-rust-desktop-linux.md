# Changeset: Build and test tddy-desktop with Bazel on Linux against a pinned WebKitGTK sysroot

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 5 — a second C toolchain sysroot, patched GTK build scripts, and a design the backlog records as unsettled
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 3/16
**PR:** [#1400](https://github.com/uppin/tddy-coder/pull/1400)

## Initial Discovery

[2026-12-26-bazel-only-rust-desktop-linux-initial-discovery.md](./2026-12-26-bazel-only-rust-desktop-linux-initial-discovery.md)

## Affected Packages

- **tddy-desktop** (`packages/tddy-desktop/src-tauri`): its Bazel targets become compatible with Linux

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-desktop-linux.md](../../ft/desktop/1-WIP/PRD-2026-12-26-bazel-only-rust-desktop-linux.md)
- [desktop/tddy-desktop-tauri.md](../../ft/desktop/tddy-desktop-tauri.md)
- [build/bazel.md](../../ft/build/bazel.md)

## Summary

A second sysroot, assembled from pinned Ubuntu 22.04 packages, serves `tddy-desktop` alone. Its glibc 2.35 is the floor the desktop bundles already have, because CI builds them on ubuntu-22.04. The acceptance list says `build` and `test`.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `tddy-desktop` is the one crate Bazel cannot build on Linux: the Bullseye sysroot has no WebKitGTK 4.1 or libsoup 3, and Bullseye never will. Cargo builds it there against apt packages.

## Responsibility

This PR owns:

- `bazel/linux-desktop-packages.json`: the pinned Ubuntu 22.04 packages (URL, SHA-256) of the desktop sysroot, per architecture
- `bazel/linux_desktop_sysroot.bzl`: the module extension that assembles them
- the platform or transition that gives only `tddy-desktop` that sysroot
- the Linux half of `packages/tddy-desktop/src-tauri/BUILD.bazel`

## Boundaries

This PR does not touch:

- production mode, the embedded dashboard and the installers (desktop-bundle)
- the Bullseye sysroot of every other target: its glibc 2.31 floor does not move

## Placement

**Streak:** `#bazel-only-rust` — 3 of 16
**Unit:** stack `desktop-linux` — position 1 of 2 (**3/16** · 14/16)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust
**Why a stack root:** it needs no other node; 14/16 desktop-bundle (#1411) build on it.

## Dependencies

None. This PR needs nothing another open PR of the streak delivers.

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `bazel/linux-desktop-packages.json`: the shape, with empty package lists
- `bazel/linux_desktop_sysroot.bzl`: the module extension's name and repositories; body to implement

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test drives this node's own files, with a stand-in `bazel` where a build would run
**Concurrent with:** 1/16 release-build (#1398), 2/16 capability-tests (#1399), 4/16 rust-analyzer-tests (#1404), 5/16 excluded-tests (#1401), 6/16 rust-lint (#1402), 7/16 bazel-test-shards (#1403), 8/16 restructure-bazel (#1405), 9/16 coverage-bazel (#1406), 10/16 vm-tests (#1407)
**Blocks:** 14/16 desktop-bundle (#1411): the Linux bundles wrap that binary

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ✅ RESOLVED HERE — [2026-12-25-bazel-linux-webkitgtk-hermetic.md](../todo/2026-12-25-bazel-linux-webkitgtk-hermetic.md)

A third route, not listed there: a desktop-only Ubuntu 22.04 sysroot instead of moving every binary or building WebKit.

## Scope

- [ ] Resolve the package closure of `libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev`, `libjavascriptcoregtk-4.1-dev` and `libgtk-3-dev` on Ubuntu 22.04 for amd64 and arm64, and record URL and SHA-256 for each.
- [ ] Write the extension: unpack the packages into one sysroot and fix absolute links and `.pc` prefixes.
- [ ] Register it as a second `cc.target` reached only through a constraint `tddy-desktop` sets; prove another binary's action keys are unchanged.
- [ ] Point the GTK `-sys` crates' pkg-config at the sysroot; never at the host.
- [ ] Drop the incompatibility `select`, turn the `macos-*` lines into `build` and `test`, and run them on a host with no WebKitGTK installed.
- [ ] Run the desktop suites on Linux and fix what differs.
- [ ] Delete `--skip_incompatible_explicit_targets` if nothing else needs it.
- [ ] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

Every desktop target is `@platforms//:incompatible` on Linux; the acceptance list says `macos-build` and `macos-test`. With the guard lifted, exactly three build scripts fail: javascriptcore-rs-sys, soup3-sys and webkit2gtk-sys.

### State B (Target)

A second sysroot, assembled from pinned Ubuntu 22.04 packages, serves `tddy-desktop` alone. Its glibc 2.35 is the floor the desktop bundles already have, because CI builds them on ubuntu-22.04. The acceptance list says `build` and `test`.

### Delta (What's Changing)

- **tddy-desktop** (`packages/tddy-desktop/src-tauri`): its Bazel targets become compatible with Linux
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [ ] Resolve the package closure of `libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev`, `libjavascriptcoregtk-4.1-dev` and `libgtk-3-dev` on Ubuntu 22.04 for amd64 and arm64, and record URL and SHA-256 for each.
2. [ ] Write the extension: unpack the packages into one sysroot and fix absolute links and `.pc` prefixes.
3. [ ] Register it as a second `cc.target` reached only through a constraint `tddy-desktop` sets; prove another binary's action keys are unchanged.
4. [ ] Point the GTK `-sys` crates' pkg-config at the sysroot; never at the host.
5. [ ] Drop the incompatibility `select`, turn the `macos-*` lines into `build` and `test`, and run them on a host with no WebKitGTK installed.
6. [ ] Run the desktop suites on Linux and fix what differs.
7. [ ] Delete `--skip_incompatible_explicit_targets` if nothing else needs it.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `scripts/linux-desktop-sysroot.test.ts`
  - line 20: carries the WebKitGTK stack's development files on %s
  - line 35: pins every package by URL and SHA-256
  - line 49: holds the same packages on both architectures
  - line 58: has Ubuntu 22.04's glibc, so the bundles start where they start today
  - line 68: is not incompatible with Linux
  - line 72: is built and tested on every platform, not only on macOS


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- A desktop-only sysroot: a workspace-wide move to bookworm would raise every binary's glibc floor above Ubuntu 22.04's, and building WebKit from source takes hours.
- If this node stalls, the executor may move it up to just below desktop-bundle; nothing between them needs it.

## Refactoring Needed

None recorded yet.

## Validation Results

None yet.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create PRD
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
