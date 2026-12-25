#!/usr/bin/env bash
# scripts/flat-dependencies-check.sh — check the flat-dependency policy with Bazel, outside nix.
#
# Usage:
#   scripts/flat-dependencies-check.sh
#
# Runs //tools/flat-dependencies:guard_test (the edges of every target below packages/, read by the genquery
# //:flat_dependency_rules, against tools/flat-dependencies/crates.json and allowlist.json) and :lines_test under the
# same clean, nix-free environment as `scripts/bazel-acceptance.sh`, then lists the packages over or near the
# 10,000-line limit. The size list is information for rule 10 of docs/dev/guides/flat-dependencies.md: it never fails.
# Exit 0 only when the guard passes.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CLEAN_PATH="/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"

die() {
  echo "flat-dependencies-check: $*" >&2
  exit 1
}

bazel_bin="$(PATH="$CLEAN_PATH" command -v bazel || PATH="$CLEAN_PATH" command -v bazelisk || true)"
[[ -n "$bazel_bin" ]] || die "neither bazel nor bazelisk is on $CLEAN_PATH (see docs/dev/guides/bazel.md)"
case "$(cd "$(dirname "$bazel_bin")" && pwd -P)/$(basename "$bazel_bin")" in
  /nix/*) die "$bazel_bin resolves under /nix; the Bazel check must not depend on nix" ;;
esac

bazel_version="$(tr -d '[:space:]' <"$ROOT/.bazelversion")"
[[ -n "$bazel_version" ]] || die ".bazelversion is empty"

run_bazel() {
  (cd "$ROOT" && env -i \
    HOME="$HOME" \
    USER="${USER:-$(id -un)}" \
    LOGNAME="${LOGNAME:-$(id -un)}" \
    TMPDIR="${TMPDIR:-/tmp}" \
    TERM="${TERM:-dumb}" \
    PATH="$CLEAN_PATH" \
    USE_BAZEL_VERSION="$bazel_version" \
    "$bazel_bin" --nohome_rc "$@")
}

echo "flat-dependencies-check: running //tools/flat-dependencies:guard_test and :lines_test"
test_rc=0
run_bazel test //tools/flat-dependencies:guard_test //tools/flat-dependencies:lines_test || test_rc=$?

echo "flat-dependencies-check: packages over or near the 10,000-line limit (rule 10; information only)"
(cd "$ROOT" && PATH="$CLEAN_PATH" python3 tools/flat-dependencies/lines.py | awk 'NR == 1 || / (over|near) the limit$/')

if [ "$test_rc" -ne 0 ]; then
  echo "flat-dependencies-check: ✗ the guard above names what breaks the policy; the size list still printed" >&2
  exit "$test_rc"
fi
echo "flat-dependencies-check: ✓ the flat-dependency guard passes"
