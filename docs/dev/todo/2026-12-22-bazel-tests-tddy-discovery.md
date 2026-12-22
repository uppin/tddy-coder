# 2026-12-22 — Bazel: `tddy-discovery` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 7/19 (`feature/bazel-rust-2/service-clients`, PR #1310) — build(bazel): build github, discovery, work-queue and the other service-client crates with Bazel

## Why it was deferred

`tddy-discovery` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-discovery`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-discovery/tests/codebase_access_red.rs` | reads sibling packages |
| `packages/tddy-discovery/tests/no_builtin_agents_acceptance.rs` | reads sibling packages |

`bazel/acceptance/service-clients.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
