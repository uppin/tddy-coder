# 2026-12-22 — Bazel: `tddy-daemon-kernel` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-daemon-kernel` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-daemon-kernel`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-daemon-kernel/tests/kernel_surface_acceptance.rs` | reads sibling packages |
| `packages/tddy-daemon-kernel/tests/pre_exec_stages_acceptance.rs` | spawns a child process |
| `packages/tddy-daemon-kernel/tests/privilege_change_acceptance.rs` | spawns a child process |
| `packages/tddy-daemon-kernel/tests/telegram_extraction_shape.rs` | reads sibling packages |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
