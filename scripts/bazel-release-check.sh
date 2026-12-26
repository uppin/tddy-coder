#!/usr/bin/env bash
# Build a selection the way master ships it (`-c opt`), so that code which breaks only in a release
# build fails the pull request and not master.
#
#   scripts/bazel-release-check.sh <selection>
#
# <selection> is a list scripts/bazel-affected.ts wrote. Its `build` lines, the libraries and binaries,
# are built in one call; tests ship nowhere and stay in the default configuration.
#
# First //tools/release-canary:debug-only-call must build in the default configuration and must fail
# with `-c opt`. A check that accepts it would accept the real thing.
#
# Exit status: 0 everything builds, or the selection builds nothing; 1 a target failed, or the canary
# did not behave (named on stderr); 2 usage.
set -euo pipefail

# TODO(bazel-test-shards): implement
echo "bazel-release-check: not implemented" >&2
exit 70
