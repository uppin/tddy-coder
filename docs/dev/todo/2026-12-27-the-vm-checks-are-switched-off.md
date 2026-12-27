# 2026-12-27 — The VM checks are switched off, so nothing in CI boots a guest

**Category:** Future enhancement
**Source:** `#bazel-only-rust` 16/16 (`feature/bazel-only-rust/single-api-build`), operator's decision of 2026-12-27

## Why

The four jobs of `.github/workflows/vm-tests.yml` (VM boot control, Cloudinit VM boot, Cloudinit + nix + tddy,
VM images) each compiled with Bazel from cold and took runners the required checks waited for. The workflow was
disabled in GitHub (`gh workflow disable vm-tests.yml`); the file is unchanged. None of its checks is required.

What nothing checks meanwhile: the launcher against a real guest, a cloud-init bake that is booted, and
`./install --systemd --headless` in a guest up to a daemon that answers. The `qemu` tests that boot no guest still
run in the Bazel check.

## What would close it

Turn the workflow back on (`gh workflow enable vm-tests.yml`) once runners are free, or run it on a schedule
instead of on every push and pull request. Then correct [ci.md § VM tests](../guides/ci.md#vm-tests-separate-workflow).
