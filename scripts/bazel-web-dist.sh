#!/usr/bin/env bash
# Build //packages/tddy-web:dist with Bazel and stage a writable copy of the bundle at --out.
#
#   scripts/bazel-web-dist.sh --out packages/tddy-web/dist
#
# The CI jobs that package the bundle call it. `./release` does not: it builds the bundle in the one
# Bazel build it makes (`scripts/bazel-bins.sh --web-dist`), staging it with the same
# scripts/bazel-stage-lib.sh. Bazel runs Vite itself (bazel/web.bzl), so neither nix nor bun is
# needed. `./install` and the packaging read the bundle from packages/tddy-web/dist, and the copy
# replaces what is there only after the build succeeded.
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
# shellcheck source=./bazel-stage-lib.sh
source "$ROOT/scripts/bazel-stage-lib.sh"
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

log="$(mktemp "${TMPDIR:-/tmp}/bazel-web-dist.XXXXXX")"
trap 'rm -f "$log"' EXIT
bazel_build_reporting "$log" -c opt "$TARGET" || {
  echo "bazel-web-dist: the build failed; nothing staged" >&2
  exit 1
}

# The bundle is one output directory of the target, as the build reported it.
bundle="$(built_path "$log" "$TARGET")"
if [[ -z "$bundle" ]]; then
  echo "bazel-web-dist: bazel reports no output for $TARGET; nothing staged" >&2
  exit 1
fi
stage_web_bundle "$bundle" "$out" || exit 1
