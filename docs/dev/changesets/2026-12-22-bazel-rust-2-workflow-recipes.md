# 2026-12-22 — Bazel: workflow-recipes

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 10/19 (`workflow-recipes`, #1312, stack `sibling-sources` position 5 of 10, on `feature/bazel-rust-2/daemon-kernel`)

- **`tddy-workflow-recipes` on Bazel**: one `tddy_rust_crate` call, 46 test targets, no exclusions (the six planned ones, five that run git and one that reads sibling packages, all pass; 21 tests in four of
  those files carry `host_git_until` markers, the stub git's remote and merge gaps, tracked by `2026-12-22-git-stub-host-git-markers.md`). It moved from `_OFF_BAZEL` to `_ON_BAZEL` in the root `BUILD.bazel`.
- **The build script is split, not run.** `build.rs` regenerates `generated/` (`schema-manifest.json`, `proto_basenames.rs`, `goal_registry.rs`) in the source tree, which a Bazel action cannot do. The generator is
  `generate_into(manifest_dir, out_dir)` in `build/generate.rs`; `build.rs` calls it over `generated/`, unchanged for cargo. `tests/generated_files_are_current.rs` includes the same file with `#[path]`,
  generates into a temporary directory and compares byte for byte, so it is the Bazel check and a cargo test. The library compiles the committed files. Negative control: a line appended to
  `generated/goal_registry.rs` fails `the_committed_goal_registry_is_what_goals_json_generates` ("generated/goal_registry.rs is out of date"); restored.
- **Two path fixes the build needed**: `schema.rs` and `schema_pipeline.rs` `include!` the generated files by a relative path (`../generated/x.rs`, the same file for cargo), and the BUILD sets
  `rustc_env = {"CARGO_MANIFEST_DIR": "packages/tddy-workflow-recipes"}` for the library's run-time reads of `proto/` and `generated/schema-manifest.json`. Skill lesson 50.
- **Two crates come back**: `tddy-service`'s in-crate tests (`unit_tests = False` removed, the crate a `dev_deps` entry) and `tddy-tui-testkit`'s `virtual_tui` (its `excluded_tests` line removed); their TODOs
  (`2026-12-22-bazel-tests-tddy-service.md`, `2026-12-22-bazel-tests-tddy-tui-testkit.md`) are deleted, and `service-clients.txt` drops the `excluded` line. `2026-12-22-bazel-workflow-recipes-build-script.md`
  is deleted (resolved here) and its name leaves the "also blocked by" columns of the other cause TODOs.
- **List:** `bazel/acceptance/workflow-recipes.txt` (48 `test` lines, 1 `build`, 0 `excluded`); `scripts/bazel-acceptance.sh --all` passes (22 lists, 776 tests).
- **Stressed** (sandboxed, uncached, load 35-40): the crate's 46 targets 5x, `tddy-service-unit` and `virtual_tui` 5x: 0 failures.
- **Checked:** negative control on `fs_port`: a planted `std::fs::read` in `src/lib.rs` failed the guard naming `src/lib.rs:75`; restored.
- **Rust changes, kept cargo-green by construction (CI's cargo run is the evidence):** `build.rs` (now a caller), `build/generate.rs` (the moved body, verbatim), the two `include!` lines, one new test file.
