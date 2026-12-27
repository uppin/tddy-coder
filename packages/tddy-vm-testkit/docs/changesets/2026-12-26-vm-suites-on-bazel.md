# 2026-12-26 — The test kit is told where the repository is

**Type:** Architecture Change

`layout::repo_root` takes the root `TDDY_VM_REPO_ROOT` names (`REPO_ROOT_ENV`, `repo_root_from`), and the one
compiled in when nothing names it: Bazel compiles in a sandbox that is gone when a test runs. The five suites
of this package are `qemu` targets, `vm_library_acceptance` among them. The builder guest runs `./release`
alone; it realises no nix dev shell.

Cross-package record: [changesets/](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-vm-tests.md).
