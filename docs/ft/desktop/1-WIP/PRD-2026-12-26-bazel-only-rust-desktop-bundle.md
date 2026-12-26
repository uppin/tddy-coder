# Bundle Tddy Desktop from a Bazel-built production binary - PRD

**Date**: 2026-12-26
**PRD Type**: Technical Improvement

## Affected Features

- [desktop/tddy-desktop-tauri.md](../../desktop/tddy-desktop-tauri.md)
- [build/snapshot-release.md](../../build/snapshot-release.md)

## Summary

Bazel builds the production binary from a staged web bundle; `bundle-desktop.sh` wraps it and compiles nothing. Output paths stay. `./desktop-dev` runs Vite and the Bazel-built development binary instead of `tauri dev`.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `tauri build` compiles with cargo and then bundles. Bazel's desktop binary is always in Tauri's development mode: it embeds no dashboard and loads `localhost:5173`.

## Proposed Changes

### What's Changing

- `//packages/tddy-desktop/src-tauri:tddy-desktop-production`: `custom-protocol` on, the web bundle embedded
- `scripts/bundle-desktop.sh --binary <file> --bundles <list> --out <dir>`
- the desktop half of `./release --desktop`, the `tauri dev` step of `./desktop-dev`, `e2e:build`
- the two `Snapshot desktop` jobs

### What's Staying the Same

- the Linux sysroot (desktop-linux)
- building the web bundle with Bazel: it stays an input made by bun
- signing and notarising
- the CLI binaries beside the app: `./release` (release-build) and `./desktop-dev --build` (dev-scripts)

## Impact Analysis

### Technical Impact

Today: `tauri build --bundles app|deb,appimage` in three places; `tauri dev` runs cargo; `install` reads `target/release/bundle/macos/Tddy Desktop.app` and `target/release/tddy-desktop`.

### User Impact

No user of the product sees a change. Contributors run the same commands.

## Implementation Plan

1. Find out whether `tauri bundle` accepts a prebuilt binary without running cargo; if it does not, write the .app, .deb and AppImage directly. Record the answer.
2. Give `tauri` a second crate_universe resolution, or a `select`, with `custom-protocol`; development targets must stay as they are.
3. Declare the web bundle as an input at the path Tauri's code generator resolves.
4. Add a marker the script can read to tell production from development.
5. Switch `./release --desktop`, `./desktop-dev` and `e2e:build` (its `wdio` feature needs a target).
6. Switch the two CI jobs and drop rustup and the `-dev` packages bundling does not need.
7. Update `snapshot-desktop.test.ts` and the desktop contracts in `tddy-e2e`.
8. Before landing, run CI on this branch with `profile=release`, the input 1/16 release-build adds, and make both `Snapshot desktop` jobs pass: they run only on master otherwise. If 1/16 is not on `master` yet, land after it.

## Acceptance Criteria

- [ ] an installed bundle opens the embedded dashboard with no Vite server running
- [ ] `Snapshot desktop` publishes the same two file names per architecture
- [ ] both `Snapshot desktop` jobs are green on this branch before it lands, and on the first master run after

## References

- Changeset: [2026-12-26-bazel-only-rust-desktop-bundle.md](../../../dev/1-WIP/2026-12-26-bazel-only-rust-desktop-bundle.md)
