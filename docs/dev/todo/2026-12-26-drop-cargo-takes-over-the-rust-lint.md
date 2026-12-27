# 2026-12-26 — the Rust lint is Bazel's; the lint-coverage guard still misses a binary's modules

**Category:** Future enhancement
**Source:** [#1402](https://github.com/uppin/tddy-coder/pull/1402) (`#bazel-only-rust` 6/16), for 15/16 drop-cargo

## What closed

`Rust lint` runs `scripts/bazel-lint.sh` over everything and no workflow lints with cargo; the required name is
Bazel's, asserted by `scripts/rust-tests-ci.test.ts`. The `Bazel lint` job left `bazel.yml`, so one head is linted
once.

## What is still open

`scripts/bazel-lint.test.ts`'s guard for uncompiled binary tests ("a binary whose own file holds tests has a target
that compiles them") reads only the binary's root file for `#[cfg(test)]`, not the modules under it: a binary whose
in-crate tests live in a module file still compiles none of them, and the guard passes. Extend the check to follow
the binary's modules (`mod` declarations of the root file, recursively) the way the rustfmt aspect follows a crate's
module tree.

Two standing facts, not defects to fix here: rustfmt is the dated nightly `rules_rust` pins, not cargo's stable one
([bazel.md § Lint](../guides/bazel.md#lint)); `cfg(not(tddy_bazel_api))` code lints empty until the dual API builds
go, which is [16/16's](2026-12-26-drop-cargo-after-every-build-is-on-bazel.md) work.
