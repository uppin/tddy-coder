# 2026-12-26 — Bazel for the Rust crates, streak 3 (9/12): `tddy-daemon`

**Type:** Feature (build infrastructure)
**PR:** [#1347](https://github.com/uppin/tddy-coder/pull/1347) · **Branch:** `feature/bazel-rust-3/daemon`
**Snapshot mode:** full

## Summary

Moved `tddy-daemon` onto Bazel (`_OFF_BAZEL` → `_ON_BAZEL`). It is the multi-user daemon's composition root
(`wiring`), with 45 workspace dependencies and 10 more for its tests. Its library, `bin-tddy-daemon`, unit target and 41
integration suites run hermetically, and none needs a host tool. Its seven suites that start a LiveKit server Docker
container are excluded (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md`). Only Tauri Desktop (`#1348`) is still off
Bazel.

## Technical changes

- **`packages/tddy-daemon/BUILD.bazel`:** `tddy_rust_crate` with `bins = {"tddy-daemon": "src/main.rs"}`, the 45
  workspace `deps` and 10 workspace `dev_deps` (taken from `Cargo.toml`), `excluded_tests` for the seven container
  suites, and `per_test_data` giving `//:workspace-cargo-files` to `test_placement`, which reads sibling packages'
  `tests/`. `test_bins` covers `:bin-tddy-daemon`, `tddy-index-daemon` and `tddy-tools`, with `stage_test_bins`.
- **Root `BUILD.bazel`:** `tddy-daemon` moves from `_OFF_BAZEL` to `_ON_BAZEL`, so it joins `FLAT_DEPENDENCY_PACKAGES`.
  `_OFF_BAZEL` now holds only `tddy-desktop/src-tauri`.
- **A fork race in the stand-in scripts:** `index_daemon_lifecycle_acceptance` failed 3 of 20 parallel runs with
  `ETXTBSY`. `std::fs::write` held a write fd to the script while a sibling test's thread forked, and the child kept it
  until exec. That suite and the five other copies of the same `write` + `set_permissions(0o755)` pair
  (`code_navigation`, `plan_dialog`, `multi_host`, `session_agent_remote`, `tests/support`) now write through
  `tddy_testing_commons::stub_scripts::write_executable_script`.
- **Flat dependencies:** no row cut and none added. A wiring crate may depend on any class. The planned cut of
  `tddy-model-registry` → `tddy-daemon` had already landed below this PR. `P360` stays: see `## Decisions` on the PR.

## Metrics (`tools/flat-dependencies/lines.py`, base `#1346` `f3bd5d6ea` → this PR)

| Target | Production lines before / after | Test lines before / after | Treatment |
|---|---|---|---|
| `tddy-daemon` | 6,170 / 6,170 | 17,516 / 17,495 (over the limit before and after) | none: the split is tracked in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md` |

## Verification

- Linux host, `linux-sandbox`, branch on `#1346` `f3bd5d6ea`:
  - `bazel/acceptance/daemon.txt` build and test lines (`tddy-daemon` and `tddy-model-registry`) plus
    `//tools/flat-dependencies:guard_test` and `:lines_test`: **51/51 pass**. That is 301 `tddy-daemon` tests and 141
    `tddy-model-registry` tests.
  - `kind(rust_test, //packages/tddy-daemon:all)` returns the same 42 targets as the list.
  - Host tools off `PATH` (`--test_env=PATH=<a copy of /usr/bin and /bin without git, tmux, ssh*, rg, gh, docker,
    the agent CLIs, node, bun, python3>`): 49/49 targets pass.
  - `--runs_per_test=20`: 3 of 20 runs of `index_daemon_lifecycle` failed (`ETXTBSY`) before the fix. After it, 840/840
    `tddy-daemon` runs passed.
  - fs_port negative control: a `std::fs::metadata` call added to `src/lib.rs` fails `test-fs_port`
    (`src/lib.rs:28`). Once it is reverted, the test passes.
  - `rustfmt --edition 2021 --check` on every changed `.rs` file: clean.
- Cargo and the full workspace are left to CI (the PR's checks).
