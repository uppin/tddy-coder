# 2026-12-23 — Bazel: a hermetic cargo and rustfmt for the tests that run them

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 21/21 (`hermetic-cargo`, #1338, stack #1322, on `feature/bazel-rust-2/crate-sweep`)

- **`tddy_rust_crate(test_toolchain = True)`** hands the Rust toolchain's own `cargo`, `rustc`, std and `rustfmt` to a crate's tests, and `tddy_workspace_bins::toolchain::toolchain_on_path()` puts them first on `PATH` with an absolute directory and a `CARGO_HOME` under the test's temporary directory. Tests whose code spawns `cargo check` or `rustfmt` by name no longer depend on a host toolchain. No new dependency; cargo runs are unchanged.
- **`tddy-index-daemon`'s two plan-apply files run on Bazel** (`code_index_service_acceptance`, `live_plans_acceptance`); their TODO is deleted.
- `tddy-code-restructuring`'s suites can take the same option (#1324 owns that crate).
- Lesson 57 in `.agents/skills/migration-to-bazel/SKILL.md`; acceptance list `bazel/acceptance/hermetic-cargo.txt`.
