#!/usr/bin/env bash
# scripts/flat-dependencies-check.sh — check the flat-dependency policy with Bazel, outside nix.
#
# Usage:
#   scripts/flat-dependencies-check.sh
#
# Runs //tools/flat-dependencies:guard_test (the edges of every target below packages/, read by the genquery
# //:flat_dependency_rules, against tools/flat-dependencies/crates.json and the row files of allowlist/) and
# :lines_test the way every script runs Bazel (scripts/bazel-run.sh), then lists the packages over or near the
# 10,000-line limit. The size list is information for rule 10 of docs/dev/guides/flat-dependencies.md: it never fails.
# Exit 0 only when the guard passes.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

echo "flat-dependencies-check: running //tools/flat-dependencies:guard_test, :api_unit_tests_test and :lines_test"
test_rc=0
"$ROOT/scripts/bazel-run.sh" test //tools/flat-dependencies:guard_test //tools/flat-dependencies:api_unit_tests_test //tools/flat-dependencies:lines_test || test_rc=$?

echo "flat-dependencies-check: packages over or near the 10,000-line limit (rule 10; information only)"
(cd "$ROOT" && python3 tools/flat-dependencies/lines.py | awk 'NR == 1 || / (over|near) the limit$/')

if [ "$test_rc" -ne 0 ]; then
  echo "flat-dependencies-check: ✗ the guard above names what breaks the policy; the size list still printed" >&2
  exit "$test_rc"
fi
echo "flat-dependencies-check: ✓ the flat-dependency guard passes"
