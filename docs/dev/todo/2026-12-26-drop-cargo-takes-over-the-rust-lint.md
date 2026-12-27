# 2026-12-26 — Move the required `Rust lint` check to `scripts/bazel-lint.sh`

**Category:** Future enhancement
**Source:** [#1402](https://github.com/uppin/tddy-coder/pull/1402) (`#bazel-only-rust` 6/16), for 15/16 drop-cargo

## What remains

`Rust lint` in `ci.yml` runs cargo's `fmt` and `clippy` and is the required check. `Bazel lint` in `bazel.yml` runs
`scripts/bazel-lint.sh` beside it ([bazel.md § Lint](../guides/bazel.md#lint)).

## Why deferred

cargo stays until Bazel covers what its lint covers, and the two have not been compared on one head in CI.

## What would close it

drop-cargo asserts, with tests:

- The job named `Rust lint` in `ci.yml` runs `scripts/bazel-lint.sh` and no cargo. The ruleset requires that name.
- `Bazel lint` leaves `bazel.yml` and the `Bazel` check's `needs`, so one head is linted once.
- `scripts/bazel-lint.sh --list-uncovered` prints nothing, and `MAY_STAY_UNCOVERED` in `scripts/bazel-lint.test.ts`
  is empty.
- The lint runner names no target it cannot build.
- Both lints have been green on one head.

Settle before cargo goes:

- rustfmt is the nightly `rules_rust` pins, not stable.
- Nothing lints `cfg(not(tddy_bazel_api))` code.
- `scripts/bazel-lint.test.ts` finds untested binaries by their root file only, not by the modules under it.
