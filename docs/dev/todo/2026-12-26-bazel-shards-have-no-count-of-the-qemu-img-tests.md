# 2026-12-26 — The Bazel check has no count of the `qemu-img` tests it runs

**Category:** Deferred from `#bazel-only-rust` (narrowed 2026-12-27: the run itself landed in pinned-qemu)
**Source:** `#bazel-only-rust` 10/16, VM tests on Bazel (#1407)

## What landed

`scripts/bazel-acceptance.sh` runs the `qemu-test` targets when `qemu` is among `--capabilities` — the
same skip checks as every other named tag, with the QEMU of `//bazel:qemu` first on the tests' PATH on
Linux — and `bazel.yml`'s shard job installs xorriso and names the capability. The 81 tests that drive
`qemu-img` run in the Bazel check, which becomes a required one when cargo is dropped.

## The gap

The skip checks fail a named target that left no log from the run, and one whose test printed
`SKIP: <why>`. They do **not** catch a target that ran 0 tests (its log holds `0 passed`, no skip line)
or a file that lost tests: the 81 can silently shrink. `scripts/bazel-vm-tests.sh --qemu-img --expect 81`
still guards the count, but in `vm-tests.yml`, which is not a required check. Keep a count somewhere
required, or decide it is not needed.
