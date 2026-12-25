# 2026-12-22 — Bazel: `tddy-vm` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 14/19 (`feature/bazel-rust-2/vm-libs`, PR #1314) — build(bazel): build the VM and QEMU library crates with Bazel

## Why it was deferred

`tddy-vm` builds under Bazel and its other tests run there. I ran each planned exclusion (skill lesson 34); eleven of the twenty planned exclusions pass as they are (`bake_provisioning_acceptance`, `build_image_acceptance`, `cloud_init_acceptance`, `cloud_init_library_paths_unit`, `image_chain_unit`, `no_disk_flattening_acceptance`, `serial_shell_unit`, `tddy_host_unit`, `tddy_host_vm_acceptance`, `vm_boot_control_acceptance`, `vm_keypair_unit`); nine stay out, and `vm_service_acceptance`, which the plan expected to pass, joins them. cargo still runs every one of them (`./test -p tddy-vm`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-vm-testkit/tests/vm_library_acceptance.rs` (moved from `tddy-vm` by the flat-dependency split PR 1) | starts `qemu-system-aarch64` (to find the UEFI firmware), which is not on the sandbox's `PATH` |

`bazel/acceptance/vm-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## Update (feature/bazel-nonhermetic/qemu-tests)

The operator decision this record waited for was taken as a separate set, not a hermetic fetch:
the nine `qemu-img`/`qemu-system` tests are `nonhermetic_tests` (`nonhermetic-test-*`, tagged
`external`/`no-sandbox`/`qemu`), run from the nix dev shell with
`./dev bazel test --config=qemu …` — qemu from `pkgs.qemu`, never fetched by Bazel, and a missing
qemu fails loudly. `vm_library_acceptance` stays excluded: it boots guests from a prepared base,
so it remains with `./vm-tests` until someone runs it in the non-hermetic set and it passes there.
`build_image_acceptance`, which ran hermetically by skipping without qemu, is non-hermetic too
now that the skip is an assertion.

## What would close it

- **Host qemu (`qemu-img`, `qemu-system-aarch64`)** — Bazel's test sandbox runs with a clean `PATH`, so the host's `/opt/homebrew/bin` is not on it. I measured the one-line way in: `bazel test --test_env=PATH=/opt/homebrew/bin:/usr/bin:/bin` makes `example_qemu_image`, `chained_overlay_unit`, `image_import_unit` and `vm_service_acceptance` pass (4 of 4). That puts the host's qemu inside the test, so the result then depends on what is installed — an operator decision I have not taken (the macro has no `test_env` pass-through for a host tool; adding one is one option, a per-target `test_run_env` is the smaller one). The hermetic route is a qemu a Bazel rule fetches or builds (an `http_archive` of a qemu release, or a `qemu` target in this repo's own build), then these tests take it as `data` and find it through `$PATH` built from runfiles. Either way, drop each `excluded` line once its test passes.

