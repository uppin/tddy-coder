# 2026-12-26 — The desktop script contracts pin Bazel

**Type:** Test

`desktop_dev_script` checks that `./desktop-dev` stages and starts the Bazel-built development binary
(`//packages/tddy-desktop/src-tauri:bin-tddy-desktop`) and forwards arguments the way it did;
`dev_runtime_binaries` and `install_script` pin the sets of `bazel/binaries.tsv` against what `install`
ships. The desktop mode's bundling contracts (`release --desktop`, the Snapshot desktop jobs) are held
by `scripts/desktop-bazel.test.ts` and `scripts/snapshot-desktop.test.ts`.

See the [cross-package entry](../../../docs/dev/changesets/2026-12-26-bazel-only-rust-desktop-bundle.md).
