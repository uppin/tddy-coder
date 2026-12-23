# 2026-12-22 — Bazel: `tddy-tui-testkit` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 7/19 (`feature/bazel-rust-2/service-clients`, PR #1310) — build(bazel): build github, discovery, work-queue and the other service-client crates with Bazel

## Why it was deferred

`tddy-tui-testkit` builds under Bazel and every test but the one below runs there. I ran each planned exclusion (skill lesson 34): the
rest passed as they were. cargo still runs every one of them (`./test -p tddy-tui-testkit`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-tui-testkit/tests/virtual_tui.rs` | `use tddy_workflow_recipes` does not resolve: that crate is not on Bazel yet (it has a build script, `2026-12-22-bazel-workflow-recipes-build-script.md`) |

`bazel/acceptance/service-clients.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **uses excluded crate `tddy-workflow-recipes`** — comes back by itself when that crate is on Bazel: the node that moves it (`#bazel-rust-2` 10/19, workflow-recipes) adds `//packages/tddy-workflow-recipes` to this crate's `dev_deps`, deletes the `excluded_tests` line and moves the file to a `test` line of its list (skill lesson 38). Nothing else in the test is known to fail.
