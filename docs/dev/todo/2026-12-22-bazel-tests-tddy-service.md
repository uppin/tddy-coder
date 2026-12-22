# 2026-12-22 — Bazel: `tddy-service` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 2/19 (`feature/bazel-rust-2/codegen`, PR #1307) — build(bazel): build tddy-service, tddy-supervisor and tddy-build with their protobuf build scripts

## Why it was deferred

`tddy-service` builds under Bazel, but these tests do not run there yet. Each was run once before it was kept here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-service`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-service/tests/unbundle_service_split.rs` | reads the `proto/` of `tddy-terminal-rpc`, which no `-cargo-files` holds and whose crate is off Bazel |
| `packages/tddy-service/src (unit tests)` | uses excluded crate tddy-workflow-recipes |

`bazel/acceptance/codegen.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **reads the `proto/` of `tddy-terminal-rpc`** — its other sibling reads (`tddy-daemon/src`, `tddy-coder/src`, the sandbox runner) pass with `test_data = ["//:workspace-cargo-files"]`. `#bazel-rust-2` 9/19 (daemon-kernel) puts `tddy-terminal-rpc` on Bazel; it declares a `proto` filegroup (as `tddy-coding-agent-specs` does for `specs`) that goes into this crate's `test_data`.
- **uses excluded crate X** — comes back by itself when X is on Bazel: the node that moves X re-enables it (skill lesson 38)
