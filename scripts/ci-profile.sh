#!/usr/bin/env bash
# ci-profile.sh — the profile a CI run builds and tests with, decided once by the build gate.
#
# Reads EVENT (github.event_name), REF (github.ref) and ASKED (the `profile` input of a manual run,
# empty otherwise); prints one line for $GITHUB_OUTPUT:
#
#   profile=release   a push to master, or a manual dispatch on master
#   profile=debug     everything else: pull requests, #forcebuild dispatches on PR branches, other refs
#
# A manual dispatch that asks for `debug` or `release` gets it, on any ref: it is how a branch runs
# the jobs that otherwise run only on master. Any other value asked for is refused.
#
# The value is also the `target/` subdirectory the profile builds into.
# See docs/dev/guides/ci.md § Master builds release (#snapshot 2/4).
set -euo pipefail

: "${EVENT:?EVENT must be set to the GitHub event name}"
: "${REF:?REF must be set to the Git ref}"

asked="${ASKED:-}"
case "$asked" in
  "" | debug | release) ;;
  *)
    echo "ci-profile: unknown profile asked for: $asked (debug or release)" >&2
    exit 1
    ;;
esac

if [ "$EVENT" = "workflow_dispatch" ] && [ -n "$asked" ]; then
  echo "profile=$asked"
elif [ "$REF" = "refs/heads/master" ] && { [ "$EVENT" = "push" ] || [ "$EVENT" = "workflow_dispatch" ]; }; then
  echo "profile=release"
else
  echo "profile=debug"
fi
