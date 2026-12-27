# 2026-12-26 — Tddy Desktop is built and bundled by Bazel (`#bazel-only-rust` 14/16)

**Type:** Architecture Change
**PR:** [#1411](https://github.com/uppin/tddy-coder/pull/1411) · **Branch:** `feature/bazel-only-rust/desktop-bundle`
**Snapshot mode:** full

## Summary

Bazel builds both Tddy Desktop binaries — the production one (`custom-protocol` on, the `tddy-web`
bundle embedded at compile time) and the development one `./desktop-dev` starts — and
`scripts/bundle-desktop.sh` wraps the production binary in the `.app`, `.dmg`, `.deb` and AppImage
that `tauri build` used to produce. Compiling Rust with cargo through `tauri` is gone from the
repository; `tauri dev`/`tauri build` and `desktop:build` no longer exist as scripts.

## Technical changes

- `//packages/tddy-desktop/src-tauri:tddy-desktop-production` compiles the same sources against the
  `custom-protocol` Tauri and `//:tddy-web-dist`; its startup log carries `tddy-desktop-mode=production`,
  which the bundling script reads to refuse a development binary (its window would be blank).
- The production variants of `tauri` and `tauri-macros` are **made from crate_universe's generated
  rules** (`tauri_production_variant` in `bazel/tauri_production.bzl` reads them with
  `native.existing_rule`); the two plugins stay copies because their `deps` is a `select()` composite
  that `existing_rule` returns opaque, pinned by `scripts/tauri-production-copies.test.ts`.
  `swap_to_production_tauri` fails when any one of its entries is not found.
- The WebDriver e2e binary (`bin-tddy-desktop-wdio`, `bun run e2e:build`) enters the resolution as a
  dev-dependency of the crate; `somepath` from the shipped binaries to the plugin is empty.
- `scripts/bundle-desktop.sh --binary <file> --bundles app|dmg|deb|appimage[,…] --out <dir>`: the
  `.deb` declares `Depends: libwebkit2gtk-4.1-0, libgtk-3-0` and `md5sums`; the `.app`'s Info.plist
  carries the bundler's keys (`CFBundleInfoDictionaryVersion`, `CFBundleDevelopmentRegion`,
  `LSMinimumSystemVersion`); the AppImage is `linuxdeploy` + its GTK plugin, downloaded against
  pinned sha256s, the plugin found on PATH (this linuxdeploy reads no `LINUXDEPLOY_PLUGIN_*`
  variable), with the WebKit helper processes copied in as the bundler does.
- `./release --desktop` builds the bundle, then the application, then (only with `--installers`) the
  rest; a failed bundle still names the installable `.app`. `./desktop-dev` builds the `dev` set and
  the app with Bazel and refuses to start in snapshot mode.
- The two `Snapshot desktop` jobs call the same script and install no Rust toolchain.
  They take the web bundle from a `Web` run of their own event: a release run started by hand on a
  branch used to pick the pull request's `Web` run, which uploads no bundle, and failed.
- `tauri dev`'s watcher is gone with `tauri dev`: `src-tauri/.taurignore` and the
  2026-09-20 restart todo are deleted.

Guide: [bazel.md § The desktop application](../guides/bazel.md#the-desktop-application). Feature docs:
[desktop/tddy-desktop-tauri.md](../../ft/desktop/tddy-desktop-tauri.md), [build/bazel.md](../../ft/build/bazel.md),
[build/snapshot-release.md](../../ft/build/snapshot-release.md).

## Backlog entries closed

- *`tauri dev` restarts the app for generated test fixtures* (2026-09-20): the watcher is gone with
  `tauri dev`; the entry and `src-tauri/.taurignore` are deleted.

## Decisions

- A second crate_universe resolution for `custom-protocol` was rejected (two compilations of every
  shared crate, distinct types across the daemon boundary); the variants live inside the generated
  repositories instead — see the changeset's full decisions in the PR description.
- The plugins' production variants are copies, not macro-made: `native.existing_rule` returns a
  `select()` composite opaque, so no macro can rewrite one label inside it. The copy's drift risk is
  pinned by a test rather than pretended away.
- An unsigned `.app` stays unsigned: tauri-bundler signs only with a signing identity or
  `APPLE_CERTIFICATE`, and neither is an input of this build.

## Not proven when this was written

macOS (the `.app`/`.dmg` paths), arm64, and the workflow changes had no run; the AppImage run on the
verification host ended where the host ends (no WebKitGTK 4.1 to deploy — CI installs it). Both
`Snapshot desktop` jobs still need the `profile=release` run before landing (orchestrator's slot).
