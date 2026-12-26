#!/usr/bin/env bash
# Lint Rust with Bazel: clippy with every warning denied, and rustfmt.
#
#   scripts/bazel-lint.sh                       every Rust target (//...)
#   scripts/bazel-lint.sh //packages/tddy-core/...
#   scripts/bazel-lint.sh --fix-format [<label>...]   rewrite instead of check formatting
#
# Before the real run each target of tools/lint-canary/canaries.txt is linted alone and must be
# rejected: a lint that accepts a known violation would accept a real one. Then one
# `bazel build --config=lint --config=format` covers the targets asked for (`.bazelrc` defines both).
#
# Exit status: 0 clean; 1 a finding, or a canary that passed (named on stderr).
set -euo pipefail

# TODO(rust-lint): implement
echo "bazel-lint: not implemented" >&2
exit 70
