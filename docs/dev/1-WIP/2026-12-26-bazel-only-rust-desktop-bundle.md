# Changeset: Bundle Tddy Desktop from a Bazel-built production binary

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 5 — Tauri's production mode, bundling outside `tauri build`, two platforms, CI and three root scripts
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 14/16
**PR:** [#1411](https://github.com/uppin/tddy-coder/pull/1411)

## Initial Discovery

[2026-12-26-bazel-only-rust-desktop-bundle-initial-discovery.md](./2026-12-26-bazel-only-rust-desktop-bundle-initial-discovery.md)

## Affected Packages

- **tddy-desktop** (`packages/tddy-desktop/src-tauri`): a production binary target; `e2e:build`
- **tddy-e2e** (`packages/tddy-e2e`): desktop script contracts

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-desktop-bundle.md](../../ft/desktop/1-WIP/PRD-2026-12-26-bazel-only-rust-desktop-bundle.md)
- [desktop/tddy-desktop-tauri.md](../../ft/desktop/tddy-desktop-tauri.md)
- [build/snapshot-release.md](../../ft/build/snapshot-release.md)

## Summary

Bazel builds the production binary from a staged web bundle; `bundle-desktop.sh` wraps it and compiles nothing. Output paths stay. `./desktop-dev` runs Vite and the Bazel-built development binary instead of `tauri dev`.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `tauri build` compiles with cargo and then bundles. Bazel's desktop binary is always in Tauri's development mode: it embeds no dashboard and loads `localhost:5173`.

## Responsibility

This PR owns:

- `//packages/tddy-desktop/src-tauri:tddy-desktop-production`: `custom-protocol` on, the web bundle embedded
- `scripts/bundle-desktop.sh --binary <file> --bundles <list> --out <dir>`
- the desktop half of `./release --desktop`, the `tauri dev` step of `./desktop-dev`, `e2e:build`
- the two `Snapshot desktop` jobs

## Boundaries

This PR does not touch:

- the Linux sysroot (desktop-linux)
- building the web bundle with Bazel: it stays an input made by bun
- signing and notarising
- the CLI binaries beside the app: `./release` (release-build) and `./desktop-dev --build` (dev-scripts)

## Placement

**Streak:** `#bazel-only-rust` — 14 of 16
**Standalone:** its planned base, `feature/bazel-only-rust/desktop-linux` (#1400), is on `master`, as are 1/16 release-build (#1398) and 11/16 dev-scripts (#1408) — this PR is cut from `master` and nothing is based on it.
**Snapshot mode:** full — the worktree builds Rust
**Why it could be planned stacked:** the Linux bundles wrap desktop-linux's binary; that work landed before this PR started.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| 3/16 desktop-linux (#1400, on `master`) | a Linux build of `tddy-desktop` | the Linux bundles wrap that binary (behaviour) | change the sysroot |

No open PR delivers a surface this PR consumes: it is implementable against `master` alone.

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `scripts/bundle-desktop.sh --binary <file> --bundles <kinds> --out <dir>`: usage, exit statuses; body to implement

## Green wave

**Wave:** 2 of 4
**Greenable independently:** yes — it needs 3/16 desktop-linux (#1400), which is on `master`
**Was concurrent with:** 11/16 dev-scripts (#1408), 12/16 snapshot-packages (#1409), 13/16 livekit-tests (#1410) — all standalone PRs off `master` now
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ⚠ DURING — [2026-09-20-tauri-dev-restarts-the-app-for-generated-test-fixtures.md](../todo/2026-09-20-tauri-dev-restarts-the-app-for-generated-test-fixtures.md)

`tauri dev`'s watcher goes away with it; check whether the entry can be closed at wrap.

### ⚠ DURING — [2026-09-18-desktop-install-configures-no-identity.md](../todo/2026-09-18-desktop-install-configures-no-identity.md)

Unchanged; the installed config stays as it is.

## Scope

- [ ] Find out whether `tauri bundle` accepts a prebuilt binary without running cargo; if it does not, write the .app, .deb and AppImage directly. Record the answer.
- [ ] Give `tauri` a second crate_universe resolution, or a `select`, with `custom-protocol`; development targets must stay as they are.
- [ ] Declare the web bundle as an input at the path Tauri's code generator resolves.
- [ ] Add a marker the script can read to tell production from development.
- [ ] Switch `./release --desktop`, `./desktop-dev` and `e2e:build` (its `wdio` feature needs a target).
- [ ] Switch the two CI jobs and drop rustup and the `-dev` packages bundling does not need.
- [ ] Update `snapshot-desktop.test.ts` and the desktop contracts in `tddy-e2e`.
- [ ] Before landing, run CI on this branch with `profile=release`, the input 1/16 release-build adds, and make both `Snapshot desktop` jobs pass: they run only on master otherwise. If 1/16 is not on `master` yet, land after it.
- [ ] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

`tauri build --bundles app|deb,appimage` in three places; `tauri dev` runs cargo; `install` reads `target/release/bundle/macos/Tddy Desktop.app` and `target/release/tddy-desktop`.

### State B (Target)

Bazel builds the production binary from a staged web bundle; `bundle-desktop.sh` wraps it and compiles nothing. Output paths stay. `./desktop-dev` runs Vite and the Bazel-built development binary instead of `tauri dev`.

### Delta (What's Changing)

- **tddy-desktop** (`packages/tddy-desktop/src-tauri`): a production binary target; `e2e:build`
- **tddy-e2e** (`packages/tddy-e2e`): desktop script contracts
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [ ] Find out whether `tauri bundle` accepts a prebuilt binary without running cargo; if it does not, write the .app, .deb and AppImage directly. Record the answer.
2. [ ] Give `tauri` a second crate_universe resolution, or a `select`, with `custom-protocol`; development targets must stay as they are.
3. [ ] Declare the web bundle as an input at the path Tauri's code generator resolves.
4. [ ] Add a marker the script can read to tell production from development.
5. [ ] Switch `./release --desktop`, `./desktop-dev` and `e2e:build` (its `wdio` feature needs a target).
6. [ ] Switch the two CI jobs and drop rustup and the `-dev` packages bundling does not need.
7. [ ] Update `snapshot-desktop.test.ts` and the desktop contracts in `tddy-e2e`.
8. [ ] Before landing, run CI on this branch with `profile=release`, the input 1/16 release-build adds, and make both `Snapshot desktop` jobs pass: they run only on master otherwise. If 1/16 is not on `master` yet, land after it.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments, and data tests that read the workflows and lists.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `scripts/bundle-desktop.test.ts`
  - line 38: a .deb holds exactly the binary it was given
  - line 53: bundling starts no Rust build
  - line 62: a development binary is refused: its window would be blank
  - line 72: a bundle kind nobody defined is refused
- `scripts/desktop-bazel.test.ts`
  - line 25: is a target of its own that embeds the web bundle
  - line 36: ./release --desktop bundles the Bazel-built binary and runs no tauri build
  - line 41: ./desktop-dev starts the Bazel-built binary and runs no tauri dev
  - line 46: both Snapshot desktop jobs bundle the Bazel-built binary
  - line 56: the Snapshot desktop jobs install no Rust toolchain


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- The script refuses a development-mode binary: such a bundle builds, installs and shows a blank window.
- No test here needs 1/16 release-build, so the stacks stay separate; only the check before landing uses its `profile` input.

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
