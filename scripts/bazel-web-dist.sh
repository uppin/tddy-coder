#!/usr/bin/env bash
# Build //packages/tddy-web:dist with Bazel and stage a writable copy of the bundle at --out.
#
#   scripts/bazel-web-dist.sh --out packages/tddy-web/dist
#
# `./release --desktop` and `publish.sh --build` call it, so a release needs neither nix nor bun to
# build the bundle: Bazel runs Vite itself (bazel/web.bzl). `./install` and the packaging read the
# bundle from packages/tddy-web/dist, and the copy replaces what is there only after the build
# succeeded.
#
# `-c opt`, as scripts/bazel-bins.sh builds the desktop app that embeds the bundle: with the same mode the
# two share one Vite run.
#
# Runs on a host with neither nix nor bun, and on the bash 3.2 macOS ships.
#
# Exit status: 0 staged; 1 the build failed or the bundle is missing (nothing staged); 2 a wrong
# argument (Bazel not run).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BAZEL="$ROOT/scripts/bazel-run.sh"
TARGET="//packages/tddy-web:dist"

refuse() {
  echo "bazel-web-dist: $1" >&2
  echo "usage: scripts/bazel-web-dist.sh --out <dir>" >&2
  exit 2
}

out=""
while [[ $# -gt 0 ]]; do
  [[ $# -ge 2 ]] || refuse "$1 needs a value"
  case "$1" in
    --out) out="$2" ;;
    *) refuse "unknown argument: $1" ;;
  esac
  shift 2
done
[[ -n "$out" ]] || refuse "--out is required"
case "$out" in
  /*) ;;
  *) out="$ROOT/$out" ;;
esac

"$BAZEL" build -c opt "$TARGET" || {
  echo "bazel-web-dist: the build failed; nothing staged" >&2
  exit 1
}

# The bundle is one output directory of the target; `bazel cquery` names its path under the
# execution root, the way scripts/bazel-bins.sh finds its binaries.
built="$("$BAZEL" cquery -c opt --output=starlark \
  '--starlark:expr=[f.path for f in target.files.to_list()]' "$TARGET")" || {
  echo "bazel-web-dist: bazel cquery failed; nothing staged" >&2
  exit 1
}
execution_root="$("$BAZEL" info execution_root)" || {
  echo "bazel-web-dist: bazel info failed; nothing staged" >&2
  exit 1
}
bundle="$execution_root/$built"
if [[ ! -f "$bundle/index.html" ]]; then
  echo "bazel-web-dist: the built bundle holds no index.html at $built; nothing staged" >&2
  exit 1
fi

# A copy beside the destination, then a rename over it: the folder is replaced only once the whole
# copy is there, and a reader of the old folder keeps a whole tree while the copy runs.
staging="$out.staging.$$"
trap 'rm -rf "$staging"' EXIT
mkdir -p "$staging"
cp -R "$bundle/." "$staging/"
chmod -R u+w "$staging"
rm -rf "$out"
mv "$staging" "$out"
trap - EXIT
