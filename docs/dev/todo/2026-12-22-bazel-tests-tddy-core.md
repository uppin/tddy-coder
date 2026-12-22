# 2026-12-22 — Bazel: `tddy-core` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 11/11 (PR #1302, `feature/bazel-rust/core-crates`)

## Why it was deferred

`tddy-core` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-core`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-core/tests/core_facade_shape.rs` | reads the manifests and sources of sibling crates |
| `packages/tddy-core/tests/core_foundations_shape.rs` | reads the manifests and sources of sibling crates |
| `packages/tddy-core/tests/session_store_shape.rs` | reads the manifests and sources of sibling crates |

`bazel/acceptance/core-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **reads the manifests and sources of sibling crates** — these architecture tests walk
  `CARGO_MANIFEST_DIR/../<crate>/{Cargo.toml,src}` for about a dozen crates (changeset, session-store,
  session-catalog, session-actions, agent-backend, workflow-engine, presenter, …). Each of those crates'
  `BUILD.bazel` would export a `filegroup` of its `Cargo.toml` and `src/**` (a `tddy_rust_crate` option
  that declares it is the clean shape), and this crate would pass them as `test_data`. Skill lesson 16 describes the mechanism.
