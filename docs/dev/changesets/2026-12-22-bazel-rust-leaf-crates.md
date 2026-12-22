# 2026-12-22 — Bazel: the wave-1 leaf crates

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust` 2/11 (`leaf-crates`, #1293, base `bootstrap`)

Bazel files only: no Rust, `Cargo.toml`, `Cargo.lock`, `MODULE.bazel`, macro, runner or CI change.

- **Seven `BUILD.bazel` files**, each one `tddy_rust_crate` call: `tddy-askpass` (library + binary),
  `tddy-automations`, `tddy-codegen` (`default` + `tonic`, the features cargo resolves because four
  crates enable `tonic`), `tddy-demo-tui` (bin only), `tddy-limits` (dev-depends on `//packages/tddy-fs`),
  `tddy-users-file`, `tddy-workspace-bins`.
- **`bazel/acceptance/leaf-crates.txt`** passes: 20 targets built, 12/12 test targets (automations 6
  suites, codegen 7 tests, limits 3 suites, users-file 11, workspace-bins 7); `--all` ✓ (17 tests).
  Every target of the seven packages passes (15/15).
- **Left out:** `tddy-askpass/tests/stdin_relay.rs` and
  `tddy-workspace-bins/tests/workspace_bins_acceptance.rs` — both run a workspace binary
  ([askpass](../todo/2026-12-22-bazel-tests-tddy-askpass.md),
  [workspace-bins](../todo/2026-12-22-bazel-tests-tddy-workspace-bins.md)).
- **Checked:** the `tddy-limits` `fs_port` guard fails on a planted `std::fs::read` under Bazel, so it
  scans the runfiles it should.
- **Plan correction:** adding a crate needs no `MODULE.bazel` edit (`manifests` is the root only).
- **Skill:** [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) lessons 12–15.
