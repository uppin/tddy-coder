#!/usr/bin/env bash
# The Bazel package of each Cargo package named: `tddy-coder-cli` → `//packages/tddy-coder-cli`.
#
#   scripts/bazel-package.sh <cargo package>...
#
# Reads the `[package] name` of the workspace's manifests; runs neither cargo nor Bazel. One line per
# name, in order. Exit 2, naming it, for a package no manifest declares.
set -euo pipefail

# TODO(dev-scripts): implement
echo "bazel-package: not implemented" >&2
exit 70
