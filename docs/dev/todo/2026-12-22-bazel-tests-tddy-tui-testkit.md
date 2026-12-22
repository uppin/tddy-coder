# 2026-12-22 — Bazel: `tddy-tui-testkit` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 7/19 (`feature/bazel-rust-2/service-clients`, PR #1310) — build(bazel): build github, discovery, work-queue and the other service-client crates with Bazel

## Why it was deferred

`tddy-tui-testkit` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-tui-testkit`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-tui-testkit/tests/virtual_tui.rs` | uses excluded crate tddy-workflow-recipes |

`bazel/acceptance/service-clients.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **uses excluded crate X** — comes back by itself when X is on Bazel: the node that moves X re-enables it (skill lesson 38)
