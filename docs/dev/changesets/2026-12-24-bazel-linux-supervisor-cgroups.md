# 2026-12-24 — Bazel on Linux: run `tddy-supervisor` and `tddy-sandbox-cgroups` hermetic and non-hermetic tests

**Type:** Feature (build infrastructure)
**Branch:** `feature/bazel-linux-supervisor-cgroups` (standalone off `master`)
**Snapshot mode:** full

## Summary

Resolved the remaining 6 rows of `docs/dev/todo/2026-12-24-bazel-linux-sandbox-gaps.md` (`tddy-supervisor` unit + 3 real-binary integration suites, and `tddy-sandbox-cgroups` ×2) under Bazel on Linux without weakening any production security checks.

## Technical changes

- **`bazel/rust.bzl`**: extended `tddy_rust_crate` with `nonhermetic_tag = "qemu"` (backwards-compatible default for `#1351`) and `nonhermetic_unit_tests = []` (skips exact test names from `<name>-unit` and generates a sibling `nonhermetic-<name>-unit` running those exact names with `--exact` and `tags = ["external", "no-sandbox", "nonhermetic", nonhermetic_tag]`).
- **`.bazelrc`**: added `--config=host-root` (`--test_tag_filters=host-root`) and `--config=cgroups` (`--test_tag_filters=cgroups`) beside `--config=qemu`.
- **`scripts/bazel-acceptance.sh`**: added `nonhermetic-test <tag> <label>` using bash-3.2-safe arrays (macOS compatible), building every non-hermetic target hermetically and reporting its `bazel test --config=<tag>` invocation.
- **`packages/tddy-supervisor/BUILD.bazel`**: wired `test_bins = {"tddy-supervisor": ":bin-tddy-supervisor"}`, `nonhermetic_tag = "host-root"`, `nonhermetic_unit_tests` for the 35 unit tests that assert real OS ancestor ownership up to root-owned `/` (25 failing inside `linux-sandbox`'s `CLONE_NEWUSER` where host uid 0 reads as `uid 65534`, plus 10 refusal tests that previously passed vacuously on `uid 65534`), and `nonhermetic_tests` for `supervisor_service_environment.rs`, `supervisor_socket_handoff.rs`, and `supervisor_user_sockets.rs`. All 240 pure unit tests stay hermetic in `tddy-supervisor-unit`.
- **`packages/tddy-supervisor/src/policy.rs`** (inside `#[cfg(test)]`) & **`packages/tddy-supervisor/tests/support/mod.rs`**: replaced compile-time `CARGO_TARGET_TMPDIR` and hardcoded `CARGO_MANIFEST_DIR/../../target/tmp/exec-roots` with runtime trusted-ancestor probing (`CARGO_TARGET_TMPDIR` → `XDG_RUNTIME_DIR` → `getpwuid().pw_dir/.cache/...` with explicit `0700` dir creation, panicking loudly if none passes `is_trusted_exec_path_entry`), fixing Ubuntu `umask 0002` `0775` ancestors under both cargo and Bazel; canonicalized `CARGO_BIN_EXE_tddy-supervisor`.
- **`packages/tddy-sandbox-cgroups/BUILD.bazel`**: set `nonhermetic_tag = "cgroups"` and `nonhermetic_tests = ["tests/jail_smoke.rs", "tests/stdio_piping_acceptance.rs"]` (require delegated writable cgroup v2 subtree + user/net/mount namespaces); `tddy-sandbox-cgroups-unit`, `test-fs_port`, and `test-cgroups_spawn` stay hermetic.
- **Acceptance lists & docs**: updated `bazel/acceptance/codegen.txt` and `bazel/acceptance/process-tests.txt`, added `bazel/acceptance/linux-supervisor-cgroups.txt`, marked all 6 rows `✅ RESOLVED HERE` in `docs/dev/todo/2026-12-24-bazel-linux-sandbox-gaps.md`, updated `docs/dev/todo/2026-12-24-supervisor-relay-half-close-reports-gone-on-macos.md`, updated `docs/dev/guides/bazel.md`, and added Lesson 66 to `.agents/skills/migration-to-bazel/SKILL.md`.

## Verification

- **Official Bazel acceptance (nix-free `CLEAN_PATH`):**
  - `scripts/bazel-acceptance.sh bazel/acceptance/linux-supervisor-cgroups.txt bazel/acceptance/codegen.txt bazel/acceptance/process-tests.txt bazel/acceptance/vm-libs.txt` — exit 0 (111 targets built, 80/80 hermetic tests passed; 12 `qemu`, 4 `host-root`, and 2 `cgroups` targets built and reported).
  - Hermetic stress (`--nocache_test_results --runs_per_test=20 --local_test_jobs=8`): all 7 hermetic targets (`tddy-supervisor` ×4, `tddy-sandbox-cgroups` ×3) — 140/140 passed, 0 flakes.
  - Non-hermetic `host-root` (`--config=host-root --runs_per_test=20 --local_test_jobs=8`): `nonhermetic-tddy-supervisor-unit` (35 tests), `nonhermetic-test-supervisor_service_environment` (3), `nonhermetic-test-supervisor_socket_handoff` (9), `nonhermetic-test-supervisor_user_sockets` (2) — 80/80 runs passed, 0 flakes.
  - Non-hermetic `cgroups` (`--config=cgroups`): both targets fail loudly on missing `Delegate=yes` (`Permission denied (os error 13)` on `/sys/fs/cgroup/...`), never skipping.
- **Scoped Cargo gates:**
  - `./dev cargo fmt --all --check`: 0 diffs.
  - `./dev cargo clippy -p tddy-supervisor -p tddy-sandbox-cgroups --tests -- -D warnings`: 0 warnings.
  - `./dev cargo test -p tddy-supervisor --lib`: 276/276 passed (including all 48/48 `policy::tests` on `umask 0002` Ubuntu); `--test supervisor_service_environment --test supervisor_socket_handoff --test supervisor_user_sockets`: 14/14 passed.
  - `./dev cargo test -p tddy-sandbox-cgroups --lib --test cgroups_spawn --test fs_port`: 26/26 passed.
- **File length gate:** 0 production lines modified (`policy.rs` edits are all inside `#[cfg(test)]`).
