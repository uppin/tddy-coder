# 2026-12-22 — Bazel: agent-backend, coding-agent-specs and workflow-engine

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust` 10/11 (`agent-backend`, #1301, base `rpc-transports`)

No Rust, `Cargo.toml`, `Cargo.lock`, `MODULE.bazel`, runner or CI change. One macro change, in its own commit.

- **Three `BUILD.bazel` files**, each one `tddy_rust_crate` call: `tddy-agent-backend`,
  `tddy-coding-agent-specs` (beside the existing `specs` filegroup), `tddy-workflow-engine`.
- **Macro:** `tddy_rust_crate(unit_tests = False)` declares no `-unit` target, for a crate whose in-crate
  tests import a crate that is not on Bazel (`tddy-workflow-engine` → `tddy-testing-commons`). Default
  `True`: every earlier caller is unchanged.
- **`bazel/acceptance/agent-backend.txt`** passes: 52 test targets; `--all` ✓ (10 lists, 266 tests).
- **Left out:** six `tddy-agent-backend` tests the plan named plus `conversation_id_adapter_unit.rs`
  (writes a stub executable the darwin sandbox will not run); three `tddy-workflow-engine` tests and its
  in-crate tests; one `tddy-coding-agent-specs` in-crate test (`serde_json` `preserve_order` is on under
  Bazel's workspace-wide feature resolution, so rendered keys are not sorted). One TODO per crate.
- **Checked:** a planted `std::fs::read` fails the `fs_port` guard of each of the three crates.
- **Skill:** [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) lessons 29–31.
