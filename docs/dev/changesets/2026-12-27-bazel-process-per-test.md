# 2026-12-27 — Bazel runs every Rust test in a process of its own

**Type:** Fix

Plain Bazel starts a Rust test binary once and libtest runs its tests as threads of that one process.
`cargo nextest`, which the required checks use, gives each test a process. Two kinds of failure exist
only under Bazel because of that: **"Text file busy"**, when one test forks while another writes the
script it is about to run (the original failure: `git_ssh_delegates_to_the_next_tddy_tools_on_path` in
`//packages/tddy-host-roster:test-host_launch_tools_shim_acceptance`, Bazel run 52017099837; #1432
repairs that one test, and about 136 more places in 119 files have the same race), and tests that see
each other's environment variables (`std::env::set_var` in one is seen by every sibling).

This change makes Bazel run each Rust test in a process of its own. No crate and no test changes.

## The runner

[`//bazel/test_runner`](../../bazel/test_runner/src/main.rs) is put in front of every test by
`build --run_under=//bazel/test_runner` in `.bazelrc`. It acts only when `TDDY_PROCESS_PER_TEST=1` is
in its environment, which `tddy_rust_crate` sets on every `rust_test` it declares; any other program
(`bazel run`, the Python tests) it replaces itself with, arguments and all.

For a marked binary it lists the selected tests (`--list --format terse`), starts
`<binary> --exact <name> --nocapture` for each, as many at once as libtest would run threads
(`--test-threads`, else `RUST_TEST_THREADS`, else the CPUs), and prints one libtest report, so what
reads a test log (`scripts/bazel-junit.ts`, `scripts/bazel-acceptance.sh`, `scripts/bazel-test.sh`,
`scripts/bazel-vm-tests.sh`) stays as it is. Each process writes stdout and stderr into one file (in
`TEST_TMPDIR`), so a child that a test leaves behind holds no pipe open. A test passes when its
process ends with 0 **and** its own summary said `1 passed`; a process that ends without a result
fails, and the report says how it ended (`exit status: 3`, `signal: 6 (SIGABRT)`). A test's own words
are never taken out, whatever they look like; only what libtest wrote around them is stripped — which
works because libtest writes a test's result line after its output only when it runs with more than
one thread, so the runner runs each test with `--test-threads=2`. An option the runner does not take
is refused with its name; `--color` alone is accepted with its value and changes nothing (its colours
are libtest's and the tests' own). Tests start in the order of the list.

`#[serial]` orders nothing under Bazel, as it does not under nextest: it is a lock inside one
process. A target that guards something outside its process (a port, a named server) takes
`args = ["--test-threads=1"]` in its `BUILD.bazel`, with the reason beside it. No target needed one
for this change (486 hermetic test targets ran with and without the runner, same outcomes); the
`rust-analyzer` suites of `tddy-code-restructuring` keep the one they already had. Usage lives in
[docs/dev/guides/bazel.md](../guides/bazel.md) § *One process per test*.

## Design and rejected alternatives

| Alternative | Why not |
|---|---|
| A rules_rust option | 0.75.0, the pinned version, has none: `rust_test`'s executable is the libtest binary itself |
| Wrap `rust_test` in a rule of our own | Changes every test's rule kind or label, which the lint, the shards, the affected selection and the acceptance lists select by |
| cargo-nextest under Bazel | A new downloaded tool, which needs cargo's metadata files made up for every target |
| `RUST_TEST_THREADS=1` | Slow, and still one process: threads and variables a test leaves behind reach the next |
| Fix the 136 places | Every new test can bring the race back, and most of the files are being changed by open PRs |
| `test --run_under` | `bazel build` and `bazel test` then differ in an option, and each switch throws Bazel's analysis away (measured: 7 s for the workspace, against 1 s) |

Two ways to compare a suite with libtest's one process, both in the guide: run with
`--run_under=/usr/bin/env`, and know that Bazel refuses an empty `--run_under=` and that
`--test_env=TDDY_PROCESS_PER_TEST=` cannot take the mark away (a target's own `env` wins).

## Tests

- `bazel/test_runner/tests/process_per_test.rs`: 22 tests over `tests/sample.rs`, whose tests pass,
  fail, panic, abort, exit early and leave children on purpose. Those that describe libtest's own
  output already pass with the stub, which runs the suite as it is; the behaviour tests were red
  first (`every_test_has_a_process_of_its_own`, `a_test_that_aborts_fails_alone`,
  `a_test_that_exits_before_it_has_a_result_fails`, `a_child_a_test_leaves_behind_does_not_hold_the_run`,
  `an_option_the_runner_does_not_know_is_refused`).
- `scripts/bazel-process-per-test.test.ts`: the option in `.bazelrc`, and the mark on every test the
  macro declares (in CI's script-test list).

The proof on the unfixed host-shim test, 1,000 runs at a time: 42 failing runs without the runner
(41 of them "Text file busy"), 0 with it, both directly and through Bazel
(`--runs_per_test=1000`, `RUST_TEST_THREADS=8`). The ten largest suites (486 hermetic targets) ran
one package at a time with the runner off, on, and three uncached repetitions on: every run of every
package had the same outcome, and the repetitions never differed from the first on-run. The live
rust-analyzer suites (#1404) passed 136 of 136 targets with the runner and without it.
