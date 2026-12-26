#!/usr/bin/env bash
# Run the tests that boot a QEMU guest, through Bazel.
#
#   scripts/bazel-vm-tests.sh --list
#   scripts/bazel-vm-tests.sh <suite> [--expect <passed>] [--filter <test name>]
#   scripts/bazel-vm-tests.sh --all
#
# The suites are the `qemu` targets of bazel/acceptance/. Every test in them is `#[ignore]`d, so the
# script passes `--ignored`; it runs one guest at a time (fixed host ports) and streams the output.
# TDDY_CLOUDINIT_BASE_IMAGE must name a cloud image on disk; TDDY_PREBUILT_DIST_DIR and
# TDDY_VM_CONSOLE_LOG_DIR are passed on. TDDY_VM_REPO_ROOT tells the test kit where the repository is.
#
# Exit status: 0 every test passed, and with --expect exactly that many; 1 otherwise; 2 a wrong argument.
set -euo pipefail

# TODO(vm-tests): implement
echo "bazel-vm-tests: not implemented" >&2
exit 70
