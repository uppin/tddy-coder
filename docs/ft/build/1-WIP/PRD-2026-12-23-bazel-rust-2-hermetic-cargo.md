# PRD: Bazel — a hermetic cargo for the cargo-gate tests (amends [bazel.md](../bazel.md))

**Date**: 2026-12-23 · **Status**: 🚧 In Progress

Tests whose code runs `cargo check` or `rustfmt` by name run under Bazel with the Rust toolchain's own tools, not the host's, and not nix's. Cargo, nix, `./test` and CI are unchanged.
