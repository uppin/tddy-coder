# 2026-12-26 — Dropping cargo takes the 81 `qemu-img` tests out of the required checks

**Category:** Deferred from `#bazel-only-rust` (for `drop-cargo`, 15/16)
**Source:** `#bazel-only-rust` 10/16, VM tests on Bazel (#1407)

## The gap

81 tests in 13 `qemu-test` targets drive `qemu-img` and boot nothing: `tddy-vm` (10 targets),
`tddy-vm-build` (`cloud_init_layer_parent_unit`), `tddy-build-qemu` (`example_qemu_image`) and the
four non-ignored tests of `tddy-vm-testkit`'s `vm_library_acceptance`.

| Where they run | Required check? |
|---|---|
| `cargo nextest` in `ci.yml`'s `Rust tests` shards, with the nix dev shell's `qemu-img` | **yes** (`Rust tests`) |
| `vm-tests.yml`, leg `VM images (qemu-img)`, under Bazel | no |
| `bazel.yml` shards | not run: `scripts/bazel-acceptance.sh` builds a `qemu-test` line and never tests it |

So when `Rust tests` moves onto the Bazel shards and nextest goes, a change that breaks overlay
creation, the image library or the manifests can merge with every required check green.

## What has to change, in the PR that drops cargo

- `scripts/bazel-acceptance.sh`: run the `qemu-test` targets when `qemu` is among `--capabilities`
  (`bazel test --config=qemu <labels>`; without `--ignored` the guest suites run no ignored test, so
  nothing boots and no cloud image is needed). `scripts/bazel-capabilities.sh` already maps `qemu`
  to the `qemu-img` it needs.
- `bazel.yml`, the shard job: put `qemu-img` on the `PATH` the runner forwards (`apt-get install
  qemu-utils qemu-system-x86 qemu-system-arm xorriso`; Debian 12's packages of those names pass all
  81), and add `qemu` to the `--capabilities` of `Build and test the shard`.
- A count. `scripts/bazel-vm-tests.sh --qemu-img --expect 81` fails when a target silently runs
  nothing; the shards' report only counts. Keep the leg's count check somewhere required, or decide
  it is not needed.

The alternative, making `VM images (qemu-img)` a required check, is a ruleset edit and puts a
workflow that is deliberately slow and separate in front of every merge.

## Not part of this

`vm_library_acceptance`'s one ignored test needs a cloud image. cargo does not run it in any required
check either.
