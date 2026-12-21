# 2026-12-22 — Bazel: `tddy-sandbox-recipes` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 11/11 (PR #1302, `feature/bazel-rust/core-crates`)

## Why it was deferred

`tddy-sandbox-recipes` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-sandbox-recipes`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-sandbox-recipes/tests/lower_network_unit.rs` | runs git |

`bazel/acceptance/core-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs git** — provide git as a declared tool (host git through a toolchain or a hermetic git) and allow it in the sandbox.
