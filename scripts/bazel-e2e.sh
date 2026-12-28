#!/usr/bin/env bash
# Build the e2e rigs with Bazel, the way the shipped binaries are built (`-c opt`).
#
#   scripts/bazel-e2e.sh build
#
# The rigs (packages/tddy-e2e/{coder,livekit,screen}) are test programs tagged `e2e` in Bazel that
# start the shipped program `tddy-coder` from outside; they link none of its code, so they are
# built apart from it. One query finds them, and one build makes them and the git stand-in
# tddy-git-stub they exec beside it. The build withholds Bazel's hidden top-level output group:
# it holds a named target's runfiles, among them the program under test, which `Release build`
# builds.
#
# Runs on a host with neither nix nor bun, like scripts/bazel-bins.sh.
#
# Exit status: 0 built; 1 the query failed or found nothing, or a build failed; 2 a wrong
# argument (Bazel not run).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BAZEL="$ROOT/scripts/bazel-run.sh"
GIT_STUB="//packages/tddy-git-stub:bin-tddy-git-stub"

refuse() {
  echo "bazel-e2e: $1" >&2
  echo "usage: scripts/bazel-e2e.sh build" >&2
  exit 2
}

[[ $# -eq 1 && "$1" == "build" ]] || refuse "takes exactly one argument: build"

# The tests tagged `e2e`, one label a line.
query="$("$BAZEL" query 'attr(tags, "\be2e\b", tests(//packages/...))')" || {
  echo "bazel-e2e: the query for the tests tagged e2e failed" >&2
  exit 1
}

targets=()
while IFS= read -r label; do
  [[ -n "$label" ]] && targets+=("$label")
done <<<"$query"
if [[ ${#targets[@]} -eq 0 ]]; then
  echo "bazel-e2e: no test is tagged e2e" >&2
  exit 1
fi

"$BAZEL" build -c opt --output_groups=-_hidden_top_level_INTERNAL_ \
  "${targets[@]}" "$GIT_STUB" || {
  echo "bazel-e2e: the build failed" >&2
  exit 1
}
