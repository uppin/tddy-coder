# 2026-12-26 — Remove the cargo half of `tddy-tools analyze coverage`

**Category:** Future enhancement
**Source:** [#1406](https://github.com/uppin/tddy-coder/pull/1406) (`#bazel-only-rust` 9/16), for 15/16 drop-cargo

## What remains

`HarnessSource::for_crate` chooses Bazel for a crate with a `BUILD.bazel` in a Bazel workspace and cargo for any
other ([rust-code-analysis.md § Who builds the tests](../../ft/coder/rust-code-analysis.md#who-builds-the-tests)).

## Why deferred

The capture serves any Rust crate, and cargo builds this repository until drop-cargo.

## What would close it

In `packages/tddy-code-analysis/src` unless another path is named:

- `harness_source/cargo.rs` with its tests, `mod cargo;`, and `HarnessSource::Cargo` with its arm in `build`.
- Both places where `HarnessSource::for_crate` answers `Cargo`: a crate with no `BUILD.bazel`, or with no
  `MODULE.bazel` above it, becomes an error. The two tests of those cases change with it.
- `Environment::Inherited`, its arm in `TestHarness::command`, and its arm in `variables_of` (`harness_source/bazel.rs`
  tests).
- `AnalysisError::Cargo` and `AnalysisError::MissingLlvmTool`, with their arms in
  `packages/tddy-index-daemon/src/status.rs`, and the words about cargo in the doc of `AnalysisError::Bazel`.
- `coverage/export.rs`: the `cargo/registry/`, `cargo/git/` and `/target/` entries of `FOREIGN_SOURCE_MARKERS`, and
  `vendored_dependency_sources_are_foreign`. `/rustc/` stays.
- The words about cargo in the docs: `packages/tddy-index-daemon/src/analyze.rs` (module doc),
  [rust-code-analysis.md](../../ft/coder/rust-code-analysis.md) § Who builds the tests and § Known limitations, the
  `analyze-code-issues` skill (the baseline and the nix dev shell), and `packages/tddy-code-analysis/README.md`.
- `flake.nix`: the `llvm-tools-preview` extension and the `PATH` entry for `llvm-cov` and `llvm-profdata`, which only
  the cargo capture reads.

Decide with the rest of drop-cargo: `cargo_manifest_dir` (`coverage.rs`) requires a `Cargo.toml` to name a crate,
and `AnalysisError::NotACrate` and the help of `--path` (`analyze_cli.rs`) say so. It stays as long as the crates
keep their `Cargo.toml`.

`which` and `tddy-sandbox-fixtures` stay: the Bazel variant and its tests use both.
