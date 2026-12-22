# 2026-12-22 — Bazel: core, presenter, tui, ssh-key and sandbox-recipes

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust` 11/11 (`core-crates`, #1302, base `agent-backend`)

No `Cargo.toml`, `Cargo.lock`, `MODULE.bazel`, macro, runner or CI change. One Rust line, in its own commit.

- **Five `BUILD.bazel` files**, each one `tddy_rust_crate` call: `tddy-core`, `tddy-presenter`, `tddy-tui`,
  `tddy-ssh-key`, `tddy-sandbox-recipes`. No annotation was needed.
- **Rust:** `tddy-tui/tests/chain_phase2_acceptance.rs` includes `view_state.rs` as
  `include_str!("../src/view_state.rs")` instead of through `CARGO_MANIFEST_DIR`, which is a runfiles-relative
  path under Bazel. Same file for cargo; the test passes under both.
- **`bazel/acceptance/core-crates.txt`** passes: 24 test targets; `--all` ✓ (11 lists, 290 tests).
- **Left out:** `tddy-core`'s `core_facade_shape`, `core_foundations_shape` and `session_store_shape` (they read
  sibling crates' manifests and sources). The plan also excluded `lower_network_unit` and
  `virtual_tui_ctrl_c_kills_child`; both pass under Bazel, so they run and their TODO files are gone.
- **Checked:** a planted `std::fs::read` fails the `fs_port` guard of presenter, tui and sandbox-recipes.
- **Skill:** [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) lessons 32–34.
