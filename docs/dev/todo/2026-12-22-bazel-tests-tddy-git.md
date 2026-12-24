# 2026-12-22 — Bazel: `tddy-git` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 7/11 (PR #1298, `feature/bazel-rust/restructure-git`)

## Why it was deferred

`tddy-git` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-git`, CI).

✅ RESOLVED HERE in #1321. `as_user_worktree.rs` moved to the stub first; then the stub learned to honour `remote.<name>.uploadpack` (spawn and wait: a blocking script blocks the fetch for the bound to kill, a non-zero exit fails the fetch as git does, exit 0 falls through to the local transfer), so `bounded_remote_git.rs` moved too. No row left.

`bazel/acceptance/restructure-git.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs git** — provide git as a declared tool (host git through a toolchain or a hermetic git) and allow it in the sandbox.
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
