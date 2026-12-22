# 2026-12-22 — Bazel: `tddy-vm` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 14/19 (`feature/bazel-rust-2/vm-libs`, PR #1314) — build(bazel): build the VM and QEMU library crates with Bazel

## Why it was deferred

`tddy-vm` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-vm`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-vm/tests/bake_provisioning_acceptance.rs` | spawns a child process |
| `packages/tddy-vm/tests/build_image_acceptance.rs` | spawns a child process |
| `packages/tddy-vm/tests/chained_overlay_unit.rs` | spawns a child process |
| `packages/tddy-vm/tests/cloud_init_acceptance.rs` | spawns a child process |
| `packages/tddy-vm/tests/cloud_init_library_paths_unit.rs` | needs docker |
| `packages/tddy-vm/tests/image_chain_acceptance.rs` | spawns a child process |
| `packages/tddy-vm/tests/image_chain_unit.rs` | reads sibling packages |
| `packages/tddy-vm/tests/image_import_unit.rs` | spawns a child process |
| `packages/tddy-vm/tests/library_unit.rs` | spawns a child process; writes and runs an executable |
| `packages/tddy-vm/tests/no_disk_flattening_acceptance.rs` | reads sibling packages |
| `packages/tddy-vm/tests/relative_library_root_unit.rs` | spawns a child process |
| `packages/tddy-vm/tests/serial_shell_unit.rs` | spawns a child process |
| `packages/tddy-vm/tests/tddy_host_unit.rs` | runs git |
| `packages/tddy-vm/tests/tddy_host_vm_acceptance.rs` | spawns a child process |
| `packages/tddy-vm/tests/tddy_host_vm_rpc.rs` | spawns a child process; reads sibling packages |
| `packages/tddy-vm/tests/vm_boot_control_acceptance.rs` | spawns a child process |
| `packages/tddy-vm/tests/vm_keypair_unit.rs` | writes and runs an executable |
| `packages/tddy-vm/tests/vm_library_acceptance.rs` | spawns a child process |
| `packages/tddy-vm/tests/vm_login_seed_unit.rs` | spawns a child process |
| `packages/tddy-vm/tests/vm_manifest_unit.rs` | spawns a child process |

`bazel/acceptance/vm-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **needs docker** — a container runtime is not available to Bazel tests; keep on cargo or tag `requires-network`/`no-sandbox` with a docker check
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **runs git** — the stub git (operator decision 2026-12-22): every test runs `tddy-git-stub` from `#bazel-rust-2` 8/19 (git-stub-local) on; remotes `#bazel-rust-2` 11/19 (git-stub-remotes), diffs `#bazel-rust-2` 13/19 (git-stub-diff), merges `#bazel-rust-2` 16/19 (git-stub-merge); drop the `excluded` line once the test passes on the stub
