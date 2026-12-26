#!/usr/bin/env bash
# Build binaries of this repository with Bazel and stage them under their Cargo names.
#
#   scripts/bazel-bins.sh --profile debug|release (--set <set> | --bin <name>)... --out <dir>
#
#   scripts/bazel-bins.sh --profile release --set release --out target/release
#   scripts/bazel-bins.sh --profile debug --bin tddy-coder --bin examples/echo_server --out target/debug
#
# Names, labels and sets come from bazel/binaries.tsv. One Bazel invocation builds everything asked
# for (`-c opt` for release). `bazel cquery --output=starlark` then prints `<label><TAB><path>` for each
# target, the path relative to `bazel info execution_root`, and every file is COPIED to <dir>/<name>,
# writable and executable: the daemon finds its siblings beside its own executable, and on Linux
# `current_exe()` resolves a symlink into Bazel's output tree, where there are none.
#
# Exit status: 0 staged; 1 a build failed or a binary is missing; 2 a wrong argument (Bazel not run).
set -euo pipefail

# TODO(release-build): implement
echo "bazel-bins: not implemented" >&2
exit 70
