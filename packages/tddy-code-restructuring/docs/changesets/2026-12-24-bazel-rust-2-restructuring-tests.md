# 2026-12-24 — Bazel: run `tddy-code-restructuring`'s tidy unit tests and non-`rust-analyzer` integration suites

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 15/19 (`restructuring-tests`, #1324, stack `git-seam`, on `feature/bazel-rust-2/git-stub-diff`)

`tddy-code-restructuring`'s 21 previously skipped `runner::tidy` / `runner::tidy::format` unit tests and 16 non-`rust-analyzer` integration suites now run under Bazel (`bazel/acceptance/restructuring-tests.txt`).

- `BUILD.bazel` enables `test_toolchain = True` (#1338), removes `unit_test_skips`, and removes the 16 passing integration targets from `excluded_tests`.
- Test fixtures in `src/runner/tidy.rs`, `src/runner/tidy/format.rs`, and `tests/harness/mod.rs` call `tddy_workspace_bins::toolchain::toolchain_on_path()` (no-op under cargo).
- The six remaining `CARGO_BIN_EXE_fake_lsp` spawn sites (`tests/harness/mod.rs`, `tests/facade_imports/mod.rs`, `tests/language_support_acceptance.rs`, `tests/spawn_record_acceptance.rs`, `tests/wait_heartbeat_acceptance.rs`, `tests/workspace_root_acceptance.rs`) wrap the compile-time path in `tddy_workspace_bins::absolute_program(...)`.
- `src/spawn_record/redact.rs` (`ALLOW_LIST` + unit test in `redacted_cases`) and `tests/spawn_record_acceptance.rs` (`is_git`) recognise Bazel's `bin-tddy-git-stub` binary name alongside `tddy-git-stub` and `git`.
- All 58 remaining integration suites were run under Bazel and verified 58/58 to fail exclusively on `ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`; they remain in `excluded_tests` and in the narrowed `2026-12-22-bazel-tests-tddy-code-restructuring.md` TODO.

Verified with `scripts/bazel-acceptance.sh bazel/acceptance/restructuring-tests.txt` (18/18 passed, including `tddy-git-clone:test-clone_helper`; 360/360 across 20 parallel sandboxed runs, 0 flakes), scoped `./dev cargo fmt --all --check`, `cargo clippy -p tddy-code-restructuring --tests -- -D warnings`, and `cargo test` on `tddy-git-stub` (1,170 unit + 157 integration across 18 targets). Cross-package changeset: [`docs/dev/changesets/2026-12-24-bazel-rust-2-restructuring-tests.md`](../../../../docs/dev/changesets/2026-12-24-bazel-rust-2-restructuring-tests.md); permanent docs: [`docs/ft/build/bazel.md`](../../../../docs/ft/build/bazel.md), [`docs/dev/guides/bazel.md`](../../../../docs/dev/guides/bazel.md).
