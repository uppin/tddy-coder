# Changeset: Bazel runs every Rust test in a process of its own

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Fix
**Complexity**: 3/5 — one small std-only program, two lines of build configuration, and every Rust test target runs through it
**Snapshot mode:** full

## Affected Packages

- `bazel/test_runner` (new, built by Bazel only), `bazel/rust.bzl`, `.bazelrc`
- `scripts/bazel-process-per-test.test.ts` and the script-test list of `.github/workflows/ci.yml`
- `docs/dev/guides/bazel.md`, `docs/dev/guides/testing.md`

## Responsibility

`cargo nextest`, which the required checks use, gives every test a process of its own. Bazel starts the test binary once
and libtest runs its tests as threads of that one process. Two kinds of failure exist only there:

- **"Text file busy"**: a test writes a script with `std::fs::write` while a sibling forks; the sibling's child holds the
  write descriptor and Linux refuses to exec the script. It failed
  `//packages/tddy-host-roster:test-host_launch_tools_shim_acceptance` in #1402's Bazel run. About 136 more places in
  119 files do the same.
- **Environment races**: `std::env::set_var` in one test is seen by every other.

This PR makes Bazel run them as nextest does. It changes no crate and no test.

## Boundaries

- No test file and no `packages/` source changes. A test that fails under the runner for a reason of its own is
  reported, and serialised with `args = ["--test-threads=1"]` in its `BUILD.bazel` only when it guards something outside
  its process (a port, a named server), with the reason in a comment.
- No retry, no timeout change, no change to how Bazel schedules targets.
- `scripts/bazel-junit.ts`, `scripts/bazel-acceptance.sh`, `scripts/bazel-test.sh` and #1407's
  `scripts/bazel-vm-tests.sh` keep working unchanged: the runner prints what libtest prints.

## Design

`//bazel/test_runner` is put in front of every test by `build --run_under=//bazel/test_runner` in `.bazelrc`. It acts
only when `TDDY_PROCESS_PER_TEST=1` is in its environment, which `tddy_rust_crate` sets on every `rust_test` it declares;
any other program (`bazel run`, the Python tests) it replaces itself with, arguments and all.

For a marked binary it lists the selected tests (`--list --format terse`), starts `<binary> --exact <name> --nocapture`
for each, as many at once as libtest would run threads (`--test-threads`, else `RUST_TEST_THREADS`, else the CPUs), and
prints one libtest report. Each process writes stdout and stderr into one file, so a child that a test leaves behind
holds no pipe open. A test passes when its process ends with 0 **and** reported `1 passed`.

| Alternative | Why not |
|---|---|
| A rules_rust option | 0.75.0, the pinned version, has none: `rust_test`'s executable is the libtest binary itself |
| Wrap `rust_test` in a rule of our own | Changes every test's rule kind or label, which the lint, the shards, the affected selection and the acceptance lists select by |
| cargo-nextest under Bazel | A new downloaded tool, which needs cargo's metadata files made up for every target |
| `RUST_TEST_THREADS=1` | Slow, and still one process: threads and variables a test leaves behind reach the next |
| Fix the 136 places | Every new test can bring the race back, and most of the files are being changed by open PRs |
| `test --run_under` | `bazel build` and `bazel test` then differ in an option, and each switch throws Bazel's analysis away (measured: 7 s for the workspace, against 1 s) |

## Acceptance Tests

- `bazel/test_runner/tests/process_per_test.rs`: 22 tests over `tests/sample.rs`. Those that describe libtest's own
  output already pass with the stub, which runs the suite as it is: libtest is the reference.
- `scripts/bazel-process-per-test.test.ts`: the option in `.bazelrc`, and the marker on every test the macro declares.

## TODO

- [x] Create changeset
- [x] Write the failing tests
- [ ] TDD Green — the runner, `.bazelrc`, the macro
- [ ] Prove it on the unfixed host-shim test: fails without, passes with
- [ ] Measure the cost on a few large suites
- [ ] Update the guides
- [ ] Validate changes, wrap the documents
