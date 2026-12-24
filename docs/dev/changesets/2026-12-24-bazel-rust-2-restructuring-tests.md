# 2026-12-24 — Bazel: run `tddy-code-restructuring`'s non-`rust-analyzer` tests, tidy unit tests, and `tddy-git-clone`'s `clone_helper`

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 15/19 (`restructuring-tests`, #1324, stack `git-seam`, on `feature/bazel-rust-2/git-stub-diff`)
**Snapshot mode:** full

## Summary

Enabled all 21 previously skipped `runner::tidy` / `runner::tidy::format` in-crate unit tests and 16 non-`rust-analyzer` integration suites in `tddy-code-restructuring`, plus `clone_helper.rs` in `tddy-git-clone`, under the host-only Bazel build using `test_toolchain = True` (#1338), `test_bins` (#1319), and `tddy-git-stub` (#1318–#1323).

## Technical changes

- **`packages/tddy-code-restructuring/BUILD.bazel`**: enabled `test_toolchain = True`, removed all 21 `unit_test_skips`, and removed the 16 passing integration suites from `excluded_tests` while keeping the 58 live `rust-analyzer` suites excluded.
- **`packages/tddy-code-restructuring/src/runner/tidy.rs`**, **`src/runner/tidy/format.rs`**, **`tests/harness/mod.rs`**: call `tddy_workspace_bins::toolchain::toolchain_on_path()` inside test fixtures (`a_crate_with`, `a_package_with`, `an_empty_fixture`) so `cargo` and `rustfmt` resolve from the hermetic Bazel Rust toolchain (no-op under cargo).
- **`packages/tddy-code-restructuring/tests/{harness/mod.rs,facade_imports/mod.rs,language_support_acceptance.rs,spawn_record_acceptance.rs,wait_heartbeat_acceptance.rs,workspace_root_acceptance.rs}`**: wrapped the six remaining `CARGO_BIN_EXE_fake_lsp` sites in `tddy_workspace_bins::absolute_program(...)` so runfiles-relative paths survive `current_dir` onto a temp workspace.
- **`packages/tddy-code-restructuring/src/spawn_record/redact.rs`** & **`tests/spawn_record_acceptance.rs`**: added Bazel's lib+bin binary name `"bin-tddy-git-stub"` to `ALLOW_LIST` (with a unit test in `redacted_cases` covering allow-listing and credential redaction) and `is_git(...)`.
- **`packages/tddy-git-clone/BUILD.bazel`** & **`tests/clone_helper.rs`**: added `test_bins = {"tddy-git-clone": ":tddy-git-clone"}`, removed `excluded_tests`, wrapped `CARGO_BIN_EXE_tddy-git-clone` in `absolute_program`, and replaced host `the_git_on_path()` with `tddy_workspace_bins::git_stub::program()`.
- **Acceptance lists**: added `bazel/acceptance/restructuring-tests.txt` (18 `test` targets), removed the 16 re-enabled `excluded` lines from `bazel/acceptance/restructure-git.txt`, and removed `clone_helper.rs`'s `excluded` line from `bazel/acceptance/process-libs.txt`.
- **Skill & permanent docs**: recorded Lesson 60 in `.agents/skills/migration-to-bazel/SKILL.md` and updated [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) and [`docs/dev/guides/bazel.md`](../guides/bazel.md).

## Backlog reconciliation

- **Resolved and deleted (`docs/dev/todo/`):** `2026-12-22-bazel-tests-tddy-git-clone.md` ("Bazel: `tddy-git-clone` tests left out of the Bazel build") — `//packages/tddy-git-clone:test-clone_helper` passes under Bazel against `tddy-git-stub`.
- **Narrowed and kept (`docs/dev/todo/`):** `2026-12-22-bazel-tests-tddy-code-restructuring.md` — narrowed from 74 files + 21 unit skips to the 58 integration suites verified 58/58 to fail exclusively with `ServerNotFound("rust-analyzer: No such file or directory (os error 2)")` (outside `#1324`'s boundaries).
- **Added (`docs/dev/todo/`):** `2026-12-24-bazel-linux-sandbox-gaps.md` — records the 8 pre-existing Linux-only / `linux-sandbox` failures across `tddy-supervisor`, `tddy-sandbox-cgroups`, `tddy-process-capture`, and `tddy-remote-shell` surfaced when running `--all` on Ubuntu x86_64 (`--all` stays a macOS gate until Linux parity is addressed).
- **Code issues (`packages/tddy-code-restructuring/docs/code-issues/`):** 11 open code-shape records checked; none claimed by `#1324` and none overlap the modified files (`tidy.rs`, `format.rs`, `redact.rs`), all left untouched.

## Verification

- **Official Bazel acceptance gate:** `scripts/bazel-acceptance.sh bazel/acceptance/restructuring-tests.txt` — exit 0, 18/18 targets passed via `/usr/local/bin/bazelisk` under nix-free `CLEAN_PATH` (stress-tested 20/20 parallel sandboxed runs = 360/360 passed, 0 flakes; all 32 `bazel/acceptance/*.txt` `excluded`/TODO checks: `problems=0`).
- **Scoped Cargo gates (on `tddy-git-stub`):**
  - `./dev cargo fmt --all --check`: 0 diffs.
  - `./dev cargo clippy -p tddy-code-restructuring -p tddy-git-clone --tests -- -D warnings`: 0 warnings.
  - `tddy-git-clone`: 4/4 passed (`clone_helper` 3/3, `fs_port` 1/1).
  - `tddy-code-restructuring`: 1,170 unit + 157 integration across all 18 touched/re-enabled/guard integration targets passed, 0 failed.
- **File length gate (production lines before `#[cfg(test)]`):** `tidy.rs` 37 → 37, `format.rs` 142 → 142, `redact.rs` 151 → 153 (0 files ≥ 500).
