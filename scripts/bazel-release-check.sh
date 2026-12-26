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

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CANARY=//tools/release-canary:debug-only-call
# Bazel's exit status for "a target did not build". Any other failure says nothing about the canary.
BUILD_FAILED=1

die() {
  echo "bazel-release-check: $*" >&2
  exit 1
}

if [[ $# -ne 1 || ! -f "$1" ]]; then
  echo "usage: scripts/bazel-release-check.sh <selection>" >&2
  exit 2
fi

labels=()
while read -r directive label || [[ -n "$directive" ]]; do
  [[ "$directive" == build ]] && labels+=("$label")
done <"$1"

if [[ ${#labels[@]} -eq 0 ]]; then
  echo "bazel-release-check: the selection builds no library or binary"
  exit 0
fi

run_bazel() { "$ROOT/scripts/bazel-run.sh" "$@"; }

echo "bazel-release-check: the canary $CANARY, in the default configuration"
run_bazel build "$CANARY" || die "the canary $CANARY does not build in the default configuration, so it proves nothing"

echo "bazel-release-check: the canary with -c opt, which must fail to build"
canary_rc=0
run_bazel build -c opt "$CANARY" || canary_rc=$?
if [[ $canary_rc -eq 0 ]]; then
  die "the canary $CANARY builds with -c opt, so this check cannot see code that breaks only in a release build"
fi
if [[ $canary_rc -ne $BUILD_FAILED ]]; then
  die "Bazel exited $canary_rc on the canary $CANARY, which is not a failed build"
fi

echo "bazel-release-check: the canary failed as it must; building ${#labels[@]} library and binary target(s) with -c opt"
run_bazel build -c opt --keep_going -- "${labels[@]}" || die "the selection does not build with -c opt"
echo "bazel-release-check: the selection builds with -c opt"
