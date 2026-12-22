# 2026-12-22 — Bazel: `tddy-vm-build` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 14/19 (`feature/bazel-rust-2/vm-libs`, PR #1314) — build(bazel): build the VM and QEMU library crates with Bazel

## Why it was deferred

`tddy-vm-build` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-vm-build`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-vm-build/tests/build_image_cli_acceptance.rs` | needs docker |
| `packages/tddy-vm-build/tests/cloud_init_cli_acceptance.rs` | spawns a child process; writes and runs an executable |
| `packages/tddy-vm-build/tests/cloud_init_layer_parent_unit.rs` | spawns a child process |

`bazel/acceptance/vm-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **needs docker** — a container runtime is not available to Bazel tests; keep on cargo or tag `requires-network`/`no-sandbox` with a docker check
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
