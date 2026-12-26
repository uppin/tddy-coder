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
- [x] Find out whether `tauri bundle` accepts a prebuilt binary without running cargo; if it does not, write the .app, .deb and AppImage directly. Record the answer. — it does not: the CLI's build step owns the cargo invocation, and `tauri bundle` packages only what a `tauri build` of its own settings produced. `scripts/bundle-desktop.sh` writes the `.app`, `.dmg`, `.deb` and AppImage directly (`linuxdeploy` + its GTK plugin for the AppImage, the tools tauri's own bundler fetches).
- [x] Give `tauri` a second crate_universe resolution, or a `select`, with `custom-protocol`; development targets must stay as they are. — neither, see *Decisions & Trade-offs*: a second resolution would make the daemon's crates distinct types from the app's; four `custom-protocol` variant targets defined inside crate_universe's generated repositories are swapped in for the production library only.
- [x] Declare the web bundle as an input at the path Tauri's code generator resolves. (`//:tddy-web-dist`, an input of the production library's compile.)
- [x] Add a marker the script can read to tell production from development. (`tddy-desktop-mode=production` in the startup log line, compiled in by the production target's `rustc_env`; `strings` reads it.)
- [x] Switch `./release --desktop`, `./desktop-dev` and `e2e:build` (its `wdio` feature needs a target). (`e2e:build` stages `//packages/tddy-desktop/src-tauri:bin-tddy-desktop-wdio` as `tddy-desktop-e2e`.)
- [x] Switch the two CI jobs and drop rustup and the `-dev` packages bundling does not need. (The WebKitGTK stack stays: `linuxdeploy` walks the binary's shared libraries on the host and its GTK plugin reads the GLib/introspection `.pc` data. Dropped: rustup, the webrtc cache, clang-21 and the llvm apt repo, cmake, protoc, patchelf, and the app's own compile-time `-dev` packages.)
- [x] Update `snapshot-desktop.test.ts` and the desktop contracts in `tddy-e2e`. (`snapshot-desktop.test.ts` pins the new job shape; the tddy-e2e desktop contract targets — `//packages/tddy-e2e:test-desktop_dev_script`, `:test-dev_runtime_binaries`, `:test-install_script` — pass unchanged against the new scripts.)
- [ ] Before landing, run CI on this branch with `profile=release`, the input 1/16 release-build adds, and make both `Snapshot desktop` jobs pass: they run only on master otherwise. If 1/16 is not on `master` yet, land after it. — only the orchestrator can start that run.
- [x] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [x] Guides and feature docs describe the new state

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

1. [x] Find out whether `tauri bundle` accepts a prebuilt binary without running cargo; if it does not, write the .app, .deb and AppImage directly. Record the answer.
2. [x] Give `tauri` a second crate_universe resolution, or a `select`, with `custom-protocol`; development targets must stay as they are.
3. [x] Declare the web bundle as an input at the path Tauri's code generator resolves.
4. [x] Add a marker the script can read to tell production from development.
5. [x] Switch `./release --desktop`, `./desktop-dev` and `e2e:build` (its `wdio` feature needs a target).
6. [x] Switch the two CI jobs and drop rustup and the `-dev` packages bundling does not need.
7. [x] Update `snapshot-desktop.test.ts` and the desktop contracts in `tddy-e2e`.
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
- **The planned "second crate_universe resolution" for `custom-protocol` would not have worked.** A second resolution of the same manifests in a second repository compiles every crate twice, and the two copies' types are distinct: the hosted daemon shares tokio runtimes and serde types with the application across the workspace-crate boundary, and a `tauri` from a second resolution would carry its own tokio, whose async_runtime would run the daemon's futures — tokio's runtime context is per compilation, so that panics at run time. Instead, the annotations in `MODULE.bazel` define a second target **inside each generated Tauri repository** (`tauri-macros`, whose compiled proc macro decides dev or production; `tauri`; the two plugins, which must link the production `tauri` or their types would not match the builder's), and the production library swaps to them (`bazel/tauri_production.bzl`). Everything else keeps the resolved target: one compilation of every other crate, shared by both builds. Alternatives: an unconditional annotation would flip every consumer of `tauri` (every dev build would need the web bundle); the spliced-resolution `crate.spec` route is used where it fits (below).
- **The production binary embeds the bundle from `//:tddy-web-dist`, an input of the library compile at the path tauri.conf.json's `frontendDist` resolves to.** The glob is `allow_empty` so the development targets build without the bundle; the production library's compile then fails naming the `frontendDist` path — a clear build-time error, never a binary with an empty window. A *stale* bundle cannot be detected at compile time: the order (`./release --desktop` builds the bundle first; the Snapshot jobs download the Web run's artifact of the same commit) is what keeps it fresh.
- **`tauri::is_dev()` gates `TDDY_DESKTOP_DEV_URL`**, as decided before the stage: the development binary reads the variable at start and puts it into the Tauri context's `build.devUrl` before the app is built (`src/dev_url.rs`, a pure parser with unit tests — a value that is not a URL is an error). A production binary compiles with `custom-protocol` on, so `is_dev()` is false there and the variable is ignored; `./desktop-dev` sets it instead of pinning a Vite port, so two checkouts can run desktop development at once.
- **The Snapshot desktop jobs keep the WebKitGTK `-dev` stack, and drop everything else the old cargo build probed the host for.** The build itself is hermetic (Bazel's toolchain and the desktop sysroot), but the AppImage is not: `linuxdeploy` walks the built binary's shared libraries on the host and its GTK plugin reads the GLib/introspection `.pc` data. Dropped: rustup, the webrtc cache, clang-21 and the llvm apt repo, cmake, protoc, patchelf, `libxdo`, `libssl`, `libayatana-appindicator3`, `librsvg`, `libdbus`, build-essential, `libfuse2`.
- **The e2e binary's WebDriver plugin enters the Bazel resolution as a dev-dependency.** `tauri-plugin-wdio-webdriver` is an optional dependency behind the `wdio` feature, which no workspace member enables by default, so the spliced resolution had no target for it. It is named under `[dev-dependencies]` of `tddy-desktop` as well — dev-dependencies are always part of the resolution, and the lock already lists the plugin under the package, so `Cargo.lock` does not change. Only `bin-tddy-desktop-wdio` (`testonly` — a listening WebDriver server is never shipped) links it; `somepath` from the production and development binaries to the plugin is empty, and `strings` finds the plugin in the e2e binary and not in the production one. A `crate.spec` injection was tried first and rejected: the spliced lock rewrites the workspace's real `Cargo.lock` (a synthetic root package cargo would prune), and skipping that rewrite fails the splice (`--locked`).
- **The development binary is staged by `--label`, not by a table row**: `./desktop-dev` names the label it starts (`--label tddy-desktop=//packages/tddy-desktop/src-tauri:bin-tddy-desktop`), so the label lives where it is started; the `desktop` and `desktop-e2e` sets of `bazel/binaries.tsv` hold the production and e2e binaries.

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
- [x] TDD Green — implement with quality code
- [x] Run the touched packages' tests — verify 100% pass
  - `bz test //packages/tddy-desktop/src-tauri:all --test_tag_filters=-nonhermetic`: 5/5 targets pass (the `dev_url` unit tests inside `tddy-desktop-unit` included).
  - `bz test //packages/tddy-e2e:test-desktop_dev_script :test-dev_runtime_binaries :test-install_script`: 3/3 pass.
  - `bz test //tools/flat-dependencies/...`: 3/3 pass.
  - The *CI script tests* list of ci.yml, in four parts with the given bun: 582 tests pass, 0 fail (both `prebundledDeps` tests included; node_modules was installed).
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [x] Linting and formatting on the touched crates
  - clippy (`-Dwarnings`) and rustfmt aspects on `//packages/tddy-desktop/src-tauri:all` — every target of the crate, the production target included — pass.
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
