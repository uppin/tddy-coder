# 2026-12-22 — Bazel: `tddy-index-daemon` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 19/19 (`feature/bazel-rust-2/zed-cmake`, PR #1317) — build(bazel): build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app

## Why it was deferred

`tddy-index-daemon` builds under Bazel (with its prost/tonic build script) and its other tests run there. I ran every planned exclusion (skill lesson 34): 13 of 15 pass as they are
(with `test_bins` for `fake_lsp` and the daemon, the fake server's path made absolute with `tddy_workspace_bins::absolute_program`, and `test_data` for `tddy-zed-extensions`' fixtures).
cargo still runs both files below (`./test -p tddy-index-daemon`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-index-daemon/tests/code_index_service_acceptance.rs` | three tests apply plans end to end and fail with `No such file or directory (os error 2)` or a missing run state: `a_second_plan_applies_after_a_first_ran_under_the_same_root`, `fails_an_apply_that_leaves_a_tree_the_compiler_rejects`, `refuses_a_move_of_a_file_git_does_not_track_before_writing_anything` |
| `packages/tddy-index-daemon/tests/live_plans_acceptance.rs` | `a_test_binary_move_in_plan_a_moves_plan_bs_file_hint`: the second plan still names `crates/origin/tests/golden.rs` after the first, which failed to apply |

**Proven cause (`#bazel-rust-2` 20/20):** the apply's compile gate runs `cargo check` **by name** (`packages/tddy-code-restructuring/src/runner/compile_gate.rs`, `spawns.command("cargo")`), and a Bazel test's `PATH` has no `cargo`. Run directly with `env -i PATH=/usr/bin:/bin` the three tests fail with that ENOENT; with `PATH=$HOME/.cargo/bin:/usr/bin:/bin HOME=$HOME` all pass, and through Bazel with `--test_env=PATH=$HOME/.cargo/bin:/usr/bin:/bin --test_env=HOME=$HOME` both files pass (`code_index_service_acceptance` 6.0 s, `live_plans_acceptance` 1.7 s). The note this TODO carried before — that they fail with `cargo` on `PATH` — was wrong: the helper that ran those builds cleared the environment, so the value never reached the test.

`bazel/acceptance/zed-cmake.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **a `cargo` the test can run** — two ways, and the second is the one that moves toward everything on Bazel:
  1. the host's `cargo` on the test's `PATH` (`test_run_env`, with `HOME`): an operator call, like `tmux` and `qemu-img` (the result then depends on the installed toolchain);
  2. a hermetic `cargo` from rules_rust (`@rules_rust//cargo:current_cargo_toolchain`) with `rustc` and a sysroot beside it, handed to the test as `data` with its directory on `PATH`, as `bazel/cmake.bzl` does for cmake. The fixture crates of these tests have no dependencies, so `cargo check` needs no registry. `tddy-code-restructuring`'s own apply suites (`#bazel-rust-2` 15/19) spawn the same `cargo`, so one rule serves both.
- When either lands, drop `excluded_tests` from `packages/tddy-index-daemon/BUILD.bazel` and the two `excluded` lines of `bazel/acceptance/zed-cmake.txt`, and delete this file.
