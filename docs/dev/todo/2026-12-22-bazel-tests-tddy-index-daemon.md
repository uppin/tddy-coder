# 2026-12-22 — Bazel: `tddy-index-daemon` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 19/19 (`feature/bazel-rust-2/zed-cmake`, PR #1317) — build(bazel): build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app

## Why it was deferred

`tddy-index-daemon` builds under Bazel (with its prost/tonic build script) and its other tests run there. I ran every planned exclusion (skill lesson 34): 13 of 15 pass as they are
(with `test_bins` for `fake_lsp` and the daemon, the fake server's path made absolute with `tddy_workspace_bins::absolute_program`, and `test_data` for `tddy-zed-extensions`' fixtures).
cargo still runs both files below (`./test -p tddy-index-daemon`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-index-daemon/tests/code_index_service_acceptance.rs` | three tests apply plans end to end and fail: `a_second_plan_applies_after_a_first_ran_under_the_same_root` (no run state left), `fails_an_apply_that_leaves_a_tree_the_compiler_rejects` and `refuses_a_move_of_a_file_git_does_not_track_before_writing_anything` (`No such file or directory (os error 2)`) |
| `packages/tddy-index-daemon/tests/live_plans_acceptance.rs` | `a_test_binary_move_in_plan_a_moves_plan_bs_file_hint`: the second plan still names `crates/origin/tests/golden.rs` after the first applied |

`bazel/acceptance/zed-cmake.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **the plan-apply failures** — they fail the same in Bazel's sandbox and with `--spawn_strategy=local`, and still with `cargo` and `git` on `PATH` (`--test_env=PATH=…`), so it is neither the sandbox nor a missing tool on `PATH`. The cause is not found: run
  `bazel run //packages/tddy-index-daemon:test-live_plans_acceptance -- --nocapture` and `RUST_LOG=debug` against `cargo test -p tddy-index-daemon --test live_plans_acceptance` and compare the apply's steps (the compile gate, the git index, `CARGO_HOME`/`RUSTUP_HOME` for rust-analyzer's `cargo check`).
  `tddy-code-restructuring`'s apply suites are out of Bazel for the same family of reasons (`#bazel-rust-2` 15/19).
