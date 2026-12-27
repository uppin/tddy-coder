# 2026-12-26 — The web bundle is a Bazel target of its own package

**Type:** Architecture Change

`//packages/tddy-web:dist` is the built dashboard as a `filegroup` of this package — the production
Tddy Desktop binary embeds it at compile time through `tauri.conf.json`'s `frontendDist`. The glob
lives here because this package's `BUILD.bazel` (#1401) ends the root package: a root-level glob over
`packages/tddy-web/dist/**` stopped seeing the files and the production compile failed naming
`frontendDist`. The root label `//:tddy-web-dist` is an alias to it.

See the [cross-package entry](../../../docs/dev/changesets/2026-12-26-bazel-only-rust-desktop-bundle.md).
