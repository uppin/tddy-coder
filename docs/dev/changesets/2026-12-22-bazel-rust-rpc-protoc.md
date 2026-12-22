# 2026-12-22 — Bazel: tddy-rpc and protoc from toolchains_protoc

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust` 6/11 (`rpc-protoc`, #1297, base `runtime-libs`)

Bazel files only: no Rust, `Cargo.toml`, `Cargo.lock`, runner or CI change.

- **`MODULE.bazel`:** `toolchains_protoc` 0.6.1 (BCR) with protoc `v27.3`, and a direct `rules_proto`
  dependency for the toolchain type. **`bazel/protoc.bzl`** and `//bazel:protoc` hand the toolchain's protoc
  to a build script.
- **`tddy_rust_crate`:** `build_script = True` runs `build.rs` as a `cargo_build_script`; `protoc = True`
  sets `PROTOC` to `//bazel:protoc`. Both default off; the earlier callers are unchanged (`--all` ✓).
- **`packages/tddy-rpc/BUILD.bazel`**, one `tddy_rust_crate` call using both.
- **`bazel/acceptance/rpc-protoc.txt`** passes: 15/15 test targets; `--all` ✓ (6 lists). No test left out.
- **Checked:** `aquery` shows `PROTOC` under `toolchains_protoc_hub.<platform>/bin/protoc`; without
  `protoc = True` the build script fails with "Could not find `protoc`".
- **Skill:** [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) lessons 21–23.
