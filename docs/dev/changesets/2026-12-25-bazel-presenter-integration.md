# 2026-12-25 — fix(bazel): presenter_integration tests under Bazel

**Type:** Bug fix (test infrastructure)
**Branch:** `fix/bazel-presenter-integration` (base `master`)

`tddy-coder`'s `test-presenter_integration` failed four tests under Bazel on macOS and Linux
alike (`session_dir_under_sessions_refine_uses_repo_as_working_dir`,
`tdd_workflow_starts_plan_after_feature_submit`, and the two
`submit_feature_input_…` tests): the stub git "did not exist" at
`<fixture-repo>/../_main/packages/tddy-git-stub/bin-tddy-git-stub`.

## Cause

Bazel hands tests a runfiles-relative `TDDY_GIT_BIN` (`../_main/…`); cargo hands over an
absolute path, which is why cargo never saw this. These tests change the process working
directory into their fixture repo before the workflow's first git call, and parallel tests
of one binary share that directory, so the resolver points (`tddy-git-exec`'s start
directory, and `tddy-workspace-bins`' working-directory join) captured the repo — or
another test's directory — as the base for the relative value.

Decided on review: production resolution does not grow a `TEST_SRCDIR` fallback (AGENTS.md:
no fallbacks without consent, and no code path that only works in tests). The fix is on the
test side instead.

## Change

- `packages/tddy-coder/tests/common/mod.rs`: `pin_absolute_git_bin`, called once at the top
  of `temp_dir_with_git_repo` (the setup every affected test goes through), resolves the
  stub through `tddy_workspace_bins::git_stub::program()` and rewrites `TDDY_GIT_BIN` to
  that absolute path before any test chdirs. A no-op under cargo.
- `packages/tddy-workspace-bins/src/lib.rs`: `absolute_program` — the test harness's own
  resolver — falls back to `<TEST_SRCDIR>/_main` when the working-directory join names
  nothing that exists (the same anchor that crate already uses for the test toolchain),
  with an in-crate test. `tddy-git-exec` is untouched.

## Checked (Linux arm64, Bazel only)

- `//packages/tddy-coder:test-presenter_integration` red before (17 passed, 4 failed),
  green after, and 10/10 runs.
- `//packages/tddy-git-exec:all` and `//packages/tddy-workspace-bins:all` green.
- Cargo not run locally; CI verifies the cargo side.
