# 2026-12-22 — Bazel: `tddy-service` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 2/19 (`feature/bazel-rust-2/codegen`, PR #1307) — build(bazel): build tddy-service, tddy-supervisor and tddy-build with their protobuf build scripts

## Why it was deferred

`tddy-service` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-service`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-service/tests/unbundle_service_split.rs` | reads sibling packages |
| `packages/tddy-service/src (unit tests)` | uses excluded crate tddy-workflow-recipes |

`bazel/acceptance/codegen.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
- **uses excluded crate X** — comes back by itself when X is on Bazel: the node that moves X re-enables it (skill lesson 38)
