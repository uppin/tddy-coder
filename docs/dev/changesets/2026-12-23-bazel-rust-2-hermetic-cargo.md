# Changeset: Bazel for the Rust crates, streak 2 — a hermetic cargo for the cargo-gate tests

**Date**: 2026-12-23
**Status**: ✅ Complete
**Type**: Feature (build infrastructure)
**Complexity**: 3 — toolchain files as test data, one run-time helper, two files re-enabled
**Snapshot mode:** full
**Branch**: `feature/bazel-rust-2/hermetic-cargo` · **Title**: `build(bazel): a hermetic cargo and rustfmt on the test PATH; re-enable index-daemon's two plan-apply files (#bazel-rust-2 21/21)`

## Prerequisites

- [`2026-12-22-bazel-tests-tddy-index-daemon.md`](../todo/2026-12-22-bazel-tests-tddy-index-daemon.md) — ✅ RESOLVED HERE (both files run, the TODO is deleted): the cause is proven (the apply's compile gate spawns `cargo check` by name and a Bazel test's `PATH` has no `cargo`).
- Overlap, stated: `#bazel-rust-2` 15/19 (#1324, `restructuring-tests`) plans the same toolchain `cargo` and `rustfmt` for `tddy-code-restructuring`'s 74 files. This node delivers the shared mechanism and **does not touch that crate's `BUILD.bazel`**; #1324 can use the macro option and the helper.

## Summary and background

Lesson 37 hands a test the toolchain's `cargo` as one file (`current_cargo_files`) and a relative `CARGO` — enough for `cargo metadata`. A `cargo check` needs more: `rustc` and its std sysroot beside the binary, `rustfmt` for the tidy that follows, and a `PATH` entry that is **absolute**, because the engine spawns `cargo` by name with `current_dir` on a temporary workspace, where a runfiles-relative entry no longer resolves.

## Responsibility

- a `tddy_rust_crate` option, `test_toolchain = True`: `test_data` takes `current_cargo_files`, `current_rustc_files`, `current_rustc_lib_files`, `current_rust_stdlib_files` and the rustfmt files, and `test_run_env` takes `TDDY_TOOLCHAIN_CARGO=../$(rlocationpath current_cargo_files)`
- `tddy_workspace_bins::toolchain_on_path()` — when that variable is set (Bazel only), makes its directory absolute, puts it first on `PATH` and gives cargo a `CARGO_HOME` under `TEST_TMPDIR`; a no-op under cargo, with unit tests for the path arithmetic
- `tddy-index-daemon`: `test_toolchain = True`, the helper called where its two files build their host, the two files out of `excluded_tests`
- the TODO, the list, lesson 57, the guide

## Boundaries

- No change to product code and none to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`; no CI job
- No change to `tddy-code-restructuring`'s `BUILD.bazel` (#1324's), and no `rust-analyzer`: a test that needs a real language server stays out
- No host `cargo` on the test `PATH`: the proof is that the tests pass with Bazel's `PATH=/usr/bin:/bin`

## Placement

**Streak:** `#bazel-rust-2` — n21 (after n20), stack #1322 position 12, on `feature/bazel-rust-2/crate-sweep`
**Why stacked:** it edits `tddy-index-daemon`'s `BUILD.bazel` and TODO that n20 narrowed

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n20 (#1336)` crate-sweep | the proven cause and the narrowed index-daemon TODO | takes the two files out of `excluded_tests` | re-diagnose it |
| `n19 (#1317)` zed-cmake | `tddy-index-daemon` on Bazel | adds `test_toolchain` to its BUILD | touch the cmake toolchain |

## Result

`tddy_rust_crate(test_toolchain = True)` and `tddy_workspace_bins::toolchain::toolchain_on_path()`; the toolchain's `cargo`, `rustc` and `rustfmt` found by runfiles path against `TEST_SRCDIR`. `tddy-index-daemon`'s `code_index_service_acceptance` (44 tests) and `live_plans_acceptance` pass under Bazel's `PATH=/usr/bin:/bin`; the helper's four unit tests pass. `--all` found one flake in the newly enabled file (`warming_a_root_forwards_the_servers_phases…`, 5 of 40 solo runs: the fake server's last `report`, `end` and quiescence arrive within microseconds, so the follower's extra 75% message is a race); the test collapses repeats, 100 of 100 and 20 runs at 8 jobs pass. `tddy-code-restructuring` is untouched (#1324's).

## Draft PR contract

The first push: `bazel/acceptance/hermetic-cargo.txt` and this changeset. Red: the two index-daemon labels do not exist (`no such target`) while the files are `excluded`.

## Green wave

**Wave:** 9 · **Greenable independently:** once n20 is on its branch (done) · **Blocks:** none

## Scope

- [x] `test_toolchain` macro option; the helper with unit tests
- [x] index-daemon's two files re-enabled and passing under `PATH=/usr/bin:/bin`
- [x] `scripts/bazel-acceptance.sh bazel/acceptance/hermetic-cargo.txt`, then `--all`; the stress run
- [x] Lesson 57; TODO resolved; guide

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/hermetic-cargo.txt` (exit 0), then `--all`.

```
test  //packages/tddy-workspace-bins:tddy-workspace-bins-unit
test  //packages/tddy-index-daemon:test-code_index_service_acceptance
test  //packages/tddy-index-daemon:test-live_plans_acceptance
```
