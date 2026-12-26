# 2026-12-26 — The two CLI suites run through the VM script

**Type:** Architecture Change

`build_image_cli_acceptance` and `cloud_init_cli_acceptance` run with `scripts/bazel-vm-tests.sh`, which
passes on `BUILDROOT_DIR` and `DOCKER_HOST`.

Cross-package record: [changesets/](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-vm-tests.md).
