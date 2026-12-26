#!/usr/bin/env bash
# Run Rust tests with Bazel, asked for the way cargo is asked. `./test` and `./verify` call it.
#
#   scripts/bazel-test.sh                              every hermetic test
#   scripts/bazel-test.sh -p tddy-core -p tddy-fs      every hermetic test of the packages
#   scripts/bazel-test.sh -p tddy-core --test fs_port  one integration test (tests/fs_port.rs)
#   scripts/bazel-test.sh -p tddy-core -- parses_a_plan   only tests whose name contains it
#
# Output goes to the terminal and to .verify-result.txt. The exit status is Bazel's, except that a name
# filter which matched no test anywhere fails: a green run of nothing is the wrong answer.
set -euo pipefail

# TODO(dev-scripts): implement
echo "bazel-test: not implemented" >&2
exit 70
