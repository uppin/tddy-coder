#!/usr/bin/env bash
# Run the web tests that start a Rust program, with the programs built the way they ship (`-c opt`).
#
#   scripts/bazel-web-rust.sh [--prebuilt]
#
# The tests are the targets tagged `web-rust`. Each has its program as an input, so Bazel builds it
# from the same checkout. Those tagged `livekit` too join a LiveKit server, so they run through
# scripts/bazel-livekit.sh, which starts the pinned one unless LIVEKIT_TESTKIT_WS_URL names one.
#
# With `--prebuilt` the Rust programs must come out of Bazel's cache: it first builds all the targets,
# and runs no test when Bazel ran anything but web work itself. The check `Web tests with Rust
# programs` uses it (.github/workflows/release-e2e.yml), with the entry `Release build` saved.
#
# `.bazelrc` starts tests through a Rust program; `env` starts them here without building one.
#
# Exit status: 0 passed; 1 a query failed or found nothing, a build failed, a test failed, or
# `--prebuilt` found other work Bazel did itself; 2 a wrong argument (Bazel not run).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BAZEL="$ROOT/scripts/bazel-run.sh"

# The mnemonics of the actions that build the web targets: rules_js, rules_ts and bazel/web.bzl.
# Anything else Bazel runs itself is work the release build should have held.
WEB_WORK="CopyDirectory CopyFile CopyToDirectory NpmPackageExtract TsProject TsProjectEmit TsValidateOptions TypesPackageJson ViteBundle"

# shellcheck source=scripts/bazel-prebuilt.sh
source "$ROOT/scripts/bazel-prebuilt.sh"

fail() {
  echo "bazel-web-rust: $1" >&2
  exit 1
}

prebuilt=false
if [[ $# -eq 1 && "$1" == "--prebuilt" ]]; then
  prebuilt=true
elif [[ $# -ne 0 ]]; then
  echo "usage: scripts/bazel-web-rust.sh [--prebuilt]" >&2
  exit 2
fi

# The tests tagged `web-rust` that need LiveKit (`intersect`) or do not (`except`), one label a line.
suites() {
  "$BAZEL" query "let web = attr(tags, \"\\bweb-rust\\b\", tests(//packages/...)) in \$web $1 attr(tags, \"\\blivekit\\b\", \$web)"
}

livekit="$(suites intersect)" || fail "the query for the web tests that need LiveKit failed"
others="$(suites except)" || fail "the query for the other web tests failed"
[[ -n "$livekit" && -n "$others" ]] || fail "no test tagged web-rust with LiveKit, or none without it"

flags=(--compilation_mode=opt --run_under=/usr/bin/env)

if [[ "$prebuilt" == true ]]; then
  # Labels hold no blanks, so the lists are split on purpose.
  # shellcheck disable=SC2086
  bazel_prebuilt "$WEB_WORK" "${flags[@]}" $livekit $others || fail "the release build should have held the programs"
fi

# Both run even when the first fails; the exit status is 1 when either failed.
status=0
# shellcheck disable=SC2086
"$BAZEL" test "${flags[@]}" --keep_going -- $others || status=1
# shellcheck disable=SC2086
"$ROOT/scripts/bazel-livekit.sh" "${flags[@]}" $livekit || status=1
exit "$status"
