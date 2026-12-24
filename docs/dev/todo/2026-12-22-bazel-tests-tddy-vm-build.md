# 2026-12-22 — Bazel: `tddy-vm-build` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 14/19 (`feature/bazel-rust-2/vm-libs`, PR #1314) — build(bazel): build the VM and QEMU library crates with Bazel

## Why it was deferred

`tddy-vm-build` builds under Bazel and its other tests run there. I ran each planned exclusion (skill lesson 34); two of the three planned exclusions pass as they are (`build_image_cli_acceptance`, `cloud_init_cli_acceptance`). cargo still runs every one of them (`./test -p tddy-vm-build`, CI).

| Test | Why it is left out |
|---|---|

`bazel/acceptance/vm-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## Update (feature/bazel-nonhermetic/qemu-tests)

Closed for this file: it is a `nonhermetic_tests` target (`nonhermetic-test-*`, tagged
`external`/`no-sandbox`/`qemu`), run from the nix dev shell with
`./dev bazel test --config=qemu …` — qemu from `pkgs.qemu`, never fetched by Bazel, and a missing
qemu fails loudly. Nothing of this record remains; the file stays for the PR that recorded it.

## What would close it

- **Host qemu (`qemu-img`, `qemu-system-aarch64`)** — Bazel's test sandbox runs with a clean `PATH`, so the host's `/opt/homebrew/bin` is not on it. I measured the one-line way in: `bazel test --test_env=PATH=/opt/homebrew/bin:/usr/bin:/bin` makes `example_qemu_image`, `chained_overlay_unit`, `image_import_unit` and `vm_service_acceptance` pass (4 of 4). That puts the host's qemu inside the test, so the result then depends on what is installed — an operator decision I have not taken (the macro has no `test_env` pass-through for a host tool; adding one is one option, a per-target `test_run_env` is the smaller one). The hermetic route is a qemu a Bazel rule fetches or builds (an `http_archive` of a qemu release, or a `qemu` target in this repo's own build), then these tests take it as `data` and find it through `$PATH` built from runfiles. Either way, drop each `excluded` line once its test passes.

