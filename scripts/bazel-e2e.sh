#!/usr/bin/env bash
# Build the e2e rigs with Bazel, and run the e2e tests, the way the shipped binaries are built
# (`-c opt`), and without compiling anything when what the two build checks of the run saved holds it.
#
#   scripts/bazel-e2e.sh build
#   scripts/bazel-e2e.sh test [--prebuilt]
#
# The rigs (packages/tddy-e2e/{coder,livekit,screen}) are the test programs tagged `e2e` in Bazel.
# Most start the shipped program `tddy-coder` from outside. They link none of its code, so they are
# built apart from it, together with the git stand-in tddy-git-stub that they exec beside it.
#
# `build` makes two builds, so that running the rigs later compiles nothing:
#   - The rigs that start the program, without their runfiles: those hold the program, which
#     `Release build` builds. The runfiles come through Bazel's hidden top-level output group.
#   - The other rigs, whole. Their runfiles bring what Bazel runs every test with, such as
#     //bazel/test_runner.
#
# `test` runs every test tagged `e2e`: the hermetic ones with one `bazel test`, the ones that need a
# LiveKit server (their target name starts with `nonhermetic-`) through scripts/bazel-livekit.sh.
# With `--prebuilt` it first builds all of them whole from Bazel's cache, reads the summary Bazel
# writes of what it did, and refuses to run a test when Bazel had to do work itself — the check
# `E2E tests` runs it this way, so it compiles nothing.
#
# Runs on a host with neither nix nor bun, like scripts/bazel-bins.sh.
#
# Exit status: 0 built or passed; 1 a query failed or found nothing, a build failed, a test failed,
# or `test --prebuilt` found work Bazel did itself; 2 a wrong argument (Bazel not run).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BAZEL="$ROOT/scripts/bazel-run.sh"
PROGRAM="//packages/tddy-coder-cli:bin-tddy-coder"
GIT_STUB="//packages/tddy-git-stub:bin-tddy-git-stub"

refuse() {
  echo "bazel-e2e: $1" >&2
  echo "usage: scripts/bazel-e2e.sh build" >&2
  echo "       scripts/bazel-e2e.sh test [--prebuilt]" >&2
  exit 2
}

fail() {
  echo "bazel-e2e: $1" >&2
  exit 1
}

command="${1:-}"
prebuilt=false
case "$command" in
  build) [[ $# -eq 1 ]] || refuse "build takes no further argument" ;;
  test)
    if [[ $# -eq 2 ]]; then
      [[ "$2" == "--prebuilt" ]] || refuse "test takes at most --prebuilt"
      prebuilt=true
    fi
    [[ $# -le 2 ]] || refuse "test takes at most --prebuilt"
    ;;
  *) refuse "takes 'build' or 'test [--prebuilt]'" ;;
esac

# The tests tagged `e2e` that start the program (`intersect`) or do not (`except`), one label a line.
rigs() {
  "$BAZEL" query "let e2e = attr(tags, \"\\be2e\\b\", tests(//packages/...)) in \$e2e $1 rdeps(\$e2e, $PROGRAM)"
}

starters="$(rigs intersect)" || fail "the query for the e2e tests that start tddy-coder failed"
others="$(rigs except)" || fail "the query for the other e2e tests failed"
[[ -n "$starters" ]] || fail "no test tagged e2e starts tddy-coder"
[[ -n "$others" ]] || fail "every test tagged e2e starts tddy-coder, so none can be built whole"

if [[ "$command" == build ]]; then
  # Labels hold no blanks, so the lists are split on purpose.
  # shellcheck disable=SC2086
  "$BAZEL" build -c opt --output_groups=-_hidden_top_level_INTERNAL_ $starters "$GIT_STUB" || fail "the build failed"
  # shellcheck disable=SC2086
  "$BAZEL" build -c opt $others || fail "the build failed"
  exit 0
fi

# `test`: every test tagged `e2e`, against the release-mode program. The LiveKit ones (their target
# name starts with `nonhermetic-`) need a server; the rest run plain.
hermetic=()
livekit=()
# shellcheck disable=SC2086
for label in $starters $others; do
  if [[ "${label##*:}" == nonhermetic-* ]]; then
    livekit+=("$label")
  else
    hermetic+=("$label")
  fi
done

if [[ "$prebuilt" == true ]]; then
  # Build everything whole first, out of the cache the two build checks of the run filled, and read
  # the summary Bazel writes of what it did. Bazel writes it on stderr; the test stand-in prints to
  # stdout. Anything but a cache hit means the entries should have held it.
  stdout="$(mktemp)"
  stderr="$(mktemp)"
  # shellcheck disable=SC2086
  if ! "$BAZEL" build -c opt $starters $others "$GIT_STUB" >"$stdout" 2>"$stderr"; then
    cat "$stdout"
    cat "$stderr" >&2
    rm -f "$stdout" "$stderr"
    fail "the build failed"
  fi
  cat "$stdout"
  cat "$stderr" >&2
  # The summary can hold colour codes.
  summary="$(
    cat "$stdout" "$stderr" | sed -e $'s/\x1b\\[[0-9;]*m//g' \
      | grep -E '^INFO: [0-9]+ process(es)?: ' | tail -n 1 || true
  )"
  rm -f "$stdout" "$stderr"
  [[ -n "$summary" ]] || fail "Bazel did not say what it ran"
  items="${summary##*: }"
  items="${items%.}"
  built=()
  while IFS= read -r part; do
    case "$part" in
      *" remote cache hit" | *" internal" | *" disk cache hit" | *" action cache hit") ;;
      *) built+=("$part") ;;
    esac
  done < <(printf '%s\n' "$items" | sed -e 's/, /\n/g')
  if [[ ${#built[@]} -gt 0 ]]; then
    fail "Bazel did work itself: ${built[*]} — the entries of the two builds should have held it"
  fi
fi

# Both run even when the first fails; the exit status is 1 when either failed.
status=0
if [[ ${#hermetic[@]} -gt 0 ]]; then
  "$BAZEL" test -c opt --keep_going -- "${hermetic[@]}" || status=1
fi
if [[ ${#livekit[@]} -gt 0 ]]; then
  "$ROOT/scripts/bazel-livekit.sh" --compilation_mode=opt "${livekit[@]}" || status=1
fi
exit "$status"
