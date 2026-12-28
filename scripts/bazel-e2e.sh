#!/usr/bin/env bash
# Build the e2e rigs with Bazel, the way the shipped binaries are built (`-c opt`).
#
#   scripts/bazel-e2e.sh build
#
# The rigs (packages/tddy-e2e/{coder,livekit,screen}) are the test programs tagged `e2e` in Bazel.
# Most start the shipped program `tddy-coder` from outside. They link none of its code, so they are
# built apart from it, together with the git stand-in tddy-git-stub that they exec beside it.
#
# Two builds, so that running the rigs later compiles nothing:
#   - The rigs that start the program, without their runfiles: those hold the program, which
#     `Release build` builds. The runfiles come through Bazel's hidden top-level output group.
#   - The other rigs, whole. Their runfiles bring what Bazel runs every test with, such as
#     //bazel/test_runner.
#
# Runs on a host with neither nix nor bun, like scripts/bazel-bins.sh.
#
# Exit status: 0 built; 1 a query failed or found nothing, or a build failed; 2 a wrong argument
# (Bazel not run).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BAZEL="$ROOT/scripts/bazel-run.sh"
PROGRAM="//packages/tddy-coder-cli:bin-tddy-coder"
GIT_STUB="//packages/tddy-git-stub:bin-tddy-git-stub"

refuse() {
  echo "bazel-e2e: $1" >&2
  echo "usage: scripts/bazel-e2e.sh build" >&2
  exit 2
}

fail() {
  echo "bazel-e2e: $1" >&2
  exit 1
}

[[ $# -eq 1 && "$1" == "build" ]] || refuse "takes exactly one argument: build"

# The tests tagged `e2e` that start the program (`intersect`) or do not (`except`), one label a line.
rigs() {
  "$BAZEL" query "let e2e = attr(tags, \"\\be2e\\b\", tests(//packages/...)) in \$e2e $1 rdeps(\$e2e, $PROGRAM)"
}

starters="$(rigs intersect)" || fail "the query for the e2e tests that start tddy-coder failed"
others="$(rigs except)" || fail "the query for the other e2e tests failed"
[[ -n "$starters" ]] || fail "no test tagged e2e starts tddy-coder"
[[ -n "$others" ]] || fail "every test tagged e2e starts tddy-coder, so none can be built whole"

# Labels hold no blanks, so the lists are split on purpose.
# shellcheck disable=SC2086
"$BAZEL" build -c opt --output_groups=-_hidden_top_level_INTERNAL_ $starters "$GIT_STUB" || fail "the build failed"
# shellcheck disable=SC2086
"$BAZEL" build -c opt $others || fail "the build failed"
