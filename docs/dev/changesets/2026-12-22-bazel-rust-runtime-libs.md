# 2026-12-22 — Bazel: actions, lsp, pty, remote-shell and the other runtime crates

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust` 5/11 (`runtime-libs`, #1296, base `process-libs`)

Bazel files only: no Rust, `Cargo.toml`, `Cargo.lock`, `MODULE.bazel`, macro, runner or CI change.

- **Nine `BUILD.bazel` files**, each one `tddy_rust_crate` call: `tddy-actions`, `tddy-lsp` (library
  plus the `fake_lsp` binary), `tddy-metrics-store`, `tddy-process-capture`, `tddy-pty`,
  `tddy-remote-shell` (`crate_features = ["test-support"]`, cargo's self dev-dependency),
  `tddy-credential-sync`, `tddy-sandbox-cgroups` and `tddy-semantic-index`.
- **`bazel/acceptance/runtime-libs.txt`** passes: 36/36 test targets; `--all` ✓ (5 lists).
- **Native builds:** `ring`, `aws-lc-sys` and bundled SQLite built through crate_universe with no
  annotation, so nothing was left out for a third-party build.
- **Left out** (24 tests, one TODO per crate in `docs/dev/todo/2026-12-22-bazel-tests-*.md`): twelve
  `tddy-lsp` suites, `tddy-metrics-store` `session_process_metrics`, four `tddy-process-capture`, four
  `tddy-remote-shell` and three `tddy-sandbox-cgroups` suites.
- **Checked:** a planted `std::fs::read` fails the `fs_port` guard of each of the six crates that have
  one.
- **Skill:** [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) lessons 19–20.
