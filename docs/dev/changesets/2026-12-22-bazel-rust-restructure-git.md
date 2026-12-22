# 2026-12-22 — Bazel: code-restructuring, git, session-store and test-hosts

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust` 7/11 (`restructure-git`, #1298, base `rpc-protoc`)

Bazel files only: no Rust, `Cargo.toml`, `Cargo.lock`, `MODULE.bazel`, macro, runner or CI change.

- **Four `BUILD.bazel` files**, each one `tddy_rust_crate` call: `tddy-code-restructuring` (plus an
  `alias` for `bin-fake_lsp`, whose source is `tddy-lsp`'s), `tddy-git`, `tddy-session-store`,
  `tddy-test-hosts`.
- **`bazel/acceptance/restructure-git.txt`** passes: 31 test targets; `--all` ✓ (7 lists).
- **Left out:** 77 `tddy-code-restructuring` and 3 `tddy-git` integration tests, plus 21 in-crate
  `runner::tidy` tests that run `cargo` or `rustfmt` (`unit_test_skips`); one TODO per crate in
  `docs/dev/todo/2026-12-22-bazel-tests-*.md`.
- **Checked:** a planted `std::fs::read` fails the `fs_port` guard of each of the three crates that have one.
- **Skill:** [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) lessons 24–25.
