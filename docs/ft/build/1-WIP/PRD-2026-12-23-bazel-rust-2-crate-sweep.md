# PRD: Bazel — the crate sweep (amends [bazel.md](../bazel.md))

**Date**: 2026-12-23 · **Status**: 🚧 In Progress

Five test files that the crate stack left out with the cause not found run under Bazel, or their TODO records the proven cause. One of them aborts the test process on macOS (wasmtime's trap-handler thread): the requirement is that the cause is understood and, if it touches production wasmtime configuration, that is stated. Cargo, nix, `./test` and CI are unchanged.
