# 2026-12-22 — Bazel: the RPC transport crates and toolcall

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust` 9/11 (`rpc-transports`, #1300, base `session-libs`)

Bazel files only: no Rust, `Cargo.toml`, `Cargo.lock`, `MODULE.bazel`, macro, runner or CI change.

- **Six `BUILD.bazel` files**, each one `tddy_rust_crate` call: `tddy-connectrpc`, `tddy-daemon-extensions`,
  `tddy-room-client` (feature `test-support`, which dependents' dev-dependencies turn on), `tddy-stdio` (with
  its `stdio-echo-fixture` binary), `tddy-tauri-rpc`, `tddy-toolcall`. None needed an annotation.
- **`bazel/acceptance/rpc-transports.txt`** passes: 21 test targets; `--all` ✓ (9 lists, 214 tests).
- **Left out:** `tddy-connectrpc`'s `acceptance.rs` (`tddy-service`), two `tddy-daemon-extensions` tests
  (`tddy-testing-commons`), `tddy-stdio`'s `rpc_over_stdio.rs` (fixture binary through `CARGO_BIN_EXE_*`);
  one TODO per crate in `docs/dev/todo/2026-12-22-bazel-tests-*.md`.
- **Checked:** a planted `std::fs::read` fails `tddy-toolcall`'s `fs_port` guard.
- **Skill:** [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) lesson 28.
