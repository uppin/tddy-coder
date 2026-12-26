# 2026-12-26 — Bazel builds and tests the desktop on Linux

**Type:** Architecture
**PR:** [#1400](https://github.com/uppin/tddy-coder/pull/1400)

`src-tauri/BUILD.bazel` builds the binary and the tests for `//bazel:desktop_<cpu>`, whose sysroot holds WebKitGTK 4.1
([bazel.md § The desktop sysroot](../../../../docs/dev/guides/bazel.md#the-desktop-sysroot)); no target is
incompatible with Linux. The crate depends on `//packages/tddy-fs` there as its `Cargo.toml` does. The staged copy that
`tauri-build` reads carries the workspace manifest above it (`src/build_staging.rs`), without which `workspace = true`
dependencies do not resolve.
