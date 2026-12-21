# 2026-12-22 — Bazel: `tddy-sandbox-cgroups` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 5/11 (PR #1296, `feature/bazel-rust/runtime-libs`)

## Why it was deferred

`tddy-sandbox-cgroups` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-sandbox-cgroups`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-sandbox-cgroups/tests/cgroups_spawn.rs` | needs a sandbox / cgroups |
| `packages/tddy-sandbox-cgroups/tests/jail_smoke.rs` | needs a sandbox / cgroups |
| `packages/tddy-sandbox-cgroups/tests/stdio_piping_acceptance.rs` | needs a sandbox / cgroups |

`bazel/acceptance/runtime-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **needs a sandbox / cgroups** — keep on cargo: Bazel already runs tests in a sandbox, and these tests create their own.
