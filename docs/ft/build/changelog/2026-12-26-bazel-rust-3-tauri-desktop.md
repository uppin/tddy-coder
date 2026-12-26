# 2026-12-26 — Bazel for the Rust crates, streak 3 (10/12): `tddy-desktop`

**Type:** Feature (build infrastructure)
**PR:** [#1348](https://github.com/uppin/tddy-coder/pull/1348) · **Branch:** `feature/bazel-rust-3/tauri-desktop`

- **`tddy-desktop` on Bazel (macOS only, dev mode):** its library, binary, unit target and four integration suites.
  Every crate of the Rust workspace now has a `BUILD.bazel`.
- **Linux:** the targets are incompatible, because no WebKitGTK 4.1 exists for the hermetic toolchain's Debian Bullseye
  sysroot. Cargo builds the app there (`docs/dev/todo/2026-12-25-bazel-linux-webkitgtk-hermetic.md`).
- **Packaging stays on cargo:** `tauri build`, signing and the embedded `tddy-web/dist` (`./release --desktop`).
- **Docs:** [`docs/ft/build/bazel.md`](../bazel.md), [`docs/dev/guides/bazel.md`](../../../dev/guides/bazel.md), and
  lesson 79 in `.agents/skills/migration-to-bazel/SKILL.md`.
