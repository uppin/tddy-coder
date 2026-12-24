# 2026-12-22 — Bazel: `tddy-session-worktree` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 8/11 (PR #1299, `feature/bazel-rust/session-libs`)

## Why it was deferred

`tddy-session-worktree` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-session-worktree`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-session-worktree/tests/branch_base_sync_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-session-worktree/tests/branch_worktree_intent_acceptance.rs` | reads sibling packages — `include_str!` of `tddy-service/proto/tddy/v1/remote.proto` at compile time; its git moved to the stub with `#bazel-rust-2` 13/19 (git-stub-diff, PR #1323), the proto still needs the sibling sources of 1/19 (sibling-sources, PR #1306) |
| `packages/tddy-session-worktree/tests/unified_chain_base_resolution.rs` | spawns a child process; runs git |

Moved to the stub in #1321 (this node), rows closed: `remote_branch_ref_acceptance.rs`, `resume_selected_branch_acceptance.rs`, `reused_worktree_ownership.rs`, `unfetched_branch_start.rs`, `worktree_prefers_existing_for_branch.rs`, `worktree_resume_reuse.rs`, `chain_base_off_worker.rs` (uploadpack honoring).

`bazel/acceptance/session-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs git** — provide git as a declared tool (host git through a toolchain or a hermetic git) and allow it in the sandbox.
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
