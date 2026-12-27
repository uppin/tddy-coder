# 2026-12-26 — The desktop crate builds twice on Bazel

**Type:** Architecture Change

`tddy-desktop` has a production target (`tddy-desktop-production`: the `custom-protocol` Tauri, the
`tddy-web` bundle embedded at compile time, `tddy-desktop-mode=production` in the startup log) beside
the development library, binary and tests it had. The production Tauri variants are made from
crate_universe's generated rules where `native.existing_rule` can reach them (`bazel/tauri_production.bzl`);
the `wdio` WebDriver binary is a `testonly` target fed by the crate's dev-dependency on the plugin.

`scripts/bundle-desktop.sh` wraps the production binary; the crate's `tauri dev`/`tauri build` scripts
and `@tauri-apps/cli` are gone, and `src-tauri/.taurignore` (written for `tauri dev`'s watcher) with them.

See the [cross-package entry](../../../docs/dev/changesets/2026-12-26-bazel-only-rust-desktop-bundle.md).
