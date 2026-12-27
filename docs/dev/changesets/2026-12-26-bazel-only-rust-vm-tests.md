# 2026-12-26 — The QEMU suites run through Bazel

**Type:** Architecture Change

`./vm-tests`, `./run-vm-testkit` and `vm-tests.yml` build and run the VM suites with Bazel. Nothing of theirs
is built by cargo.

## The script

`scripts/bazel-vm-tests.sh` runs the `qemu` targets of `bazel/acceptance/`, ignored tests only, one guest at a
time, output streamed. Its suites are derived from the `qemu-test` lines and each file's `#[ignore]`s, so
there is no second list. A run that proved nothing fails: no test passed, a target ran none, fewer targets
reported than were asked for, a cached or skipped result, or a number of passes other than `--expect`. It asks
Bazel for no colour, because the `ci` config turns colour on and a coloured `(cached) PASSED` matches no check.
A listed target whose source shows no `#[test]` or `#[tokio::test]` is refused, since neither set would run it.

## The workflow

Four legs: boot control, the cloud-init boot, the image chain, and the tests that drive `qemu-img` and boot
nothing (13 targets, 81 tests, and the one ignored test of `vm_library_acceptance`, which needs the cloud
image). Each timeout in the workflow states what it covers.

## The test kit and the guests

- `TestkitLayout` takes the repository root from `TDDY_VM_REPO_ROOT`, which the script sets: Bazel compiles
  another path in.
- The builder guest runs `./release` alone, and no longer realises the nix dev shell.
- The tddy host bake is given 8 GB. In a `debian:12` container, `./release` on 2 CPUs held 4.15 GB of
  anonymous memory at its peak; limited to 3.8 GiB with no swap it was not killed but thrashed. A 4 GB guest
  cannot hold it.

## What no longer runs where it did

Bazel runs the `qemu` targets in `vm-tests.yml` alone, which is not a required check. The 81 `qemu-img` tests
also run in `Rust tests`, under cargo; dropping cargo takes them out of the required checks. See
[the TODO](../todo/2026-12-26-drop-cargo-must-keep-the-qemu-img-tests-required.md).

## Lint

`vm_library_acceptance.rs` was the last Rust file no Bazel target declared. `scripts/bazel-lint.test.ts` now
allows none, in place of a number per package.

## TODO entries resolved

`2026-12-22-bazel-tests-tddy-vm`, `2026-12-22-bazel-tests-tddy-vm-build` and
`2026-09-16-three-comments-claim-release-does-not-build-the-sandbox-runner`.

## Not proven when this was written

The host it was written on has no `/dev/kvm` and no QEMU.

- No leg has run on a GitHub runner, the `qemu-img` one included. It passed in a `debian:12` container with
  Debian's QEMU, not in the runner's nix dev shell.
- No booted leg has passed. Under software emulation the boot-control guests booted and were logged in to, and
  every one of its six tests then failed: five at a guest that did not power down in 120 s, one at a kernel
  install that timed out.
- The builder guest and the tddy host guest were never booted. `vm_cgroups_acceptance`,
  `vm_workspace_tool_sandbox_acceptance` and `tddy_host_vm_acceptance` run in no workflow.
- The 8 GB of the tddy host bake rests on the container measurements, not on a bake.
