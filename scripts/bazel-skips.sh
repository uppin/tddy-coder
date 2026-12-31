#!/usr/bin/env bash
# Fails a run of non-hermetic tests in which a test did not run: it skipped itself, or left no log.
#
#   scripts/bazel-skips.sh <bazel test status> <marker> <label>...
#
# libtest counts a test that prints `SKIP: <why>` (or `Skipping:`) and returns as passed. So the logs of the
# targets are read, which hold what a passing test printed only when it ran with `--test_arg=--show-output`.
# Exit 1 when a log these targets wrote after <marker> holds such a line, naming the target, the test and the
# reason, or when the run passed (<bazel test status> 0) and one of them wrote none. A log older than the
# marker is an earlier run's: Bazel keeps it for a target it did not test this time.
#
# Used by scripts/bazel-acceptance.sh --capabilities and scripts/bazel-changed.ts test --host-tools.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if [[ $# -lt 3 ]]; then
  echo "usage: bazel-skips.sh <bazel test status> <marker> <label>..." >&2
  exit 2
fi
status="$1"
marker="$2"
shift 2

testlogs="$("$ROOT/scripts/bazel-run.sh" info bazel-testlogs)" || exit 1
bad=0
for label in "$@"; do
  target="${label#//}"
  dir="$testlogs/${target%%:*}/${target##*[:/]}"
  ran=false
  while IFS= read -r log; do
    [[ "$marker" -nt "$log" ]] && continue
    ran=true
    # A passing test's output is under `---- <test> stdout ----` (`--show-output`).
    awk -v label="$label" '
      /^---- .* stdout ----$/ { test = $2 }
      # Unless it captures the output, libtest writes the line after `test <name> ... `.
      { said = $0; named = test; if (sub(/^test [^ ]+ \.\.\. /, "", said)) named = $2 }
      tolower(said) ~ /^skip(ping)?:/ {
        printf "bazel-skips: ✗ %s: %s: %s\n", label, (named == "" ? "(no test named)" : named), $0
        found = 1
      }
      END { exit found }
    ' "$log" >&2 || bad=1
  done < <(find "$dir" -name test.log 2>/dev/null)
  if ! $ran && [[ $status -eq 0 ]]; then
    echo "bazel-skips: ✗ $label: no test log from this run under $dir, so nothing says its tests ran" >&2
    bad=1
  fi
done
exit "$bad"
