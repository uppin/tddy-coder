# 2026-12-26 — The VM suites are `qemu` targets

**Type:** Architecture Change

`tddy_image_chain_acceptance`, `vm_cgroups_acceptance` and `vm_workspace_tool_sandbox_acceptance` are
`nonhermetic-test-*` targets, run by `scripts/bazel-vm-tests.sh`. As hermetic `test-*` targets they passed
with every test ignored.

Cross-package record: [changesets/](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-vm-tests.md).
