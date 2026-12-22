# 2026-12-22 — Bazel: `tddy-vm-testkit` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 14/19 (`feature/bazel-rust-2/vm-libs`, PR #1314) — build(bazel): build the VM and QEMU library crates with Bazel

## Why it was deferred

`tddy-vm-testkit` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-vm-testkit`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-vm-testkit/tests/layout_unit.rs` | needs a sandbox |
| `packages/tddy-vm-testkit/tests/recipes_unit.rs` | reads sibling packages |

`bazel/acceptance/vm-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **needs a sandbox** — the test builds its own sandbox (seatbelt / namespaces): run it with `no-sandbox` (the `test_tags` of `#bazel-rust-2` 5/19 (process-tests, PR #1308))
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
