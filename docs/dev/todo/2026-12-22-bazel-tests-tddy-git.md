# 2026-12-22 — Bazel: `tddy-git` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 7/11 (PR #1298, `feature/bazel-rust/restructure-git`)

## Why it was deferred

`tddy-git` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-git`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-git/tests/as_user_worktree.rs` | spawns a child process; runs git |
| `packages/tddy-git/tests/bounded_remote_git.rs` | spawns a child process; runs git |
| `packages/tddy-git/tests/branch_worktree_resolution.rs` | spawns a child process; runs git |

`bazel/acceptance/restructure-git.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs git** — provide git as a declared tool (host git through a toolchain or a hermetic git) and allow it in the sandbox.
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
