# 2026-12-26 — No pull request runs the `qemu-img` tests

**Category:** CI coverage gap
**Source:** `#bazel-only-rust` 10/16, VM tests on Bazel (#1407)

## The gap

No check of a pull request runs the tests that drive `qemu-img` (81 of them, in 13 `qemu-test` targets):

- `scripts/bazel-changed.ts`, which `Rust tests` runs, filters out every target tagged `external`, and these are.
  `bazel.yml` names no capability.
- `.github/workflows/vm-tests.yml` runs `scripts/bazel-vm-tests.sh --qemu-img --expect 81` once a night on `master`
  ([ci.md § VM tests](../guides/ci.md#vm-tests-separate-workflow)).

So a failing test, or a file that loses tests, is found the night after it lands. Without `--expect`,
`scripts/bazel-vm-tests.sh` fails a target that runs no test and accepts a smaller total.

## What would close it

A required check that runs `scripts/bazel-vm-tests.sh --qemu-img --expect <count>` when the change reaches those
targets, or a decision that the nightly run is enough.
