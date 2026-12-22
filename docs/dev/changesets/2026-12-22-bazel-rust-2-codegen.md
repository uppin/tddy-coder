# 2026-12-22 — Bazel: codegen

**Type:** Feature (build infrastructure) and one fix (`tddy-build` discovery)
**Streak:** `#bazel-rust-2` 2/19 (`codegen`, #1307, base `feature/bazel-rust-2/sibling-sources`)

- **Macro (own commit):** `tddy_rust_crate(build_deps = [...], build_script_srcs = [...])`; both default empty.
- **Crates:** `tddy-supervisor` (lib + `tddy-supervisor` bin), `tddy-build`, `tddy-service` (`unit_tests = False`: its in-crate tests import
  `tddy-workflow-recipes`). Build scripts run with the toolchain protoc; `tddy-codegen` is a `build_deps` of the two that use its generator.
- **Root `BUILD.bazel`:** the three crates move from `_OFF_BAZEL` to `_ON_BAZEL`; `dev.supervisor.yaml` and `supervisor.yaml.production` are exported.
- **Rust (own commit, cargo-neutral, own cargo test):** `tddy-build`'s `discover_build_manifests_on` treats a symlink to a file as a file; a symlinked
  directory is still not followed. `tests/discovery_symlinks.rs`.
- **Tests:** list `bazel/acceptance/codegen.txt`, 28 `test` targets (supervisor 7, build 9, service 11, connectrpc 1). Screened per lesson 34: 7 of 17
  planned exclusions run. Out: nine supervisor tests (`CARGO_BIN_EXE_tddy-supervisor`, `CARGO_TARGET_TMPDIR` undefined), `unbundle_service_split`
  (`tddy-terminal-rpc/proto`), one supervisor in-crate test (fails under cargo on macOS too).
- **TODOs:** `tddy-build` and `tddy-connectrpc` deleted; `tddy-supervisor` and `tddy-service` rewritten to the final set and causes; the codegen cause TODO keeps
  the 18 crates that still reach `tddy-terminal-rpc` or `tddy-index-daemon`.
- **Checked:** `--all` passes (14 lists); a planted `std::fs::read` in `tddy-supervisor` fails its `fs_port`; `cargo test` and `clippy -D warnings` of `-p tddy-build` pass.
- **Skill:** lessons 41 (build-script options), 42 (the screen over-excludes), 43 (a walk over symlinks).
