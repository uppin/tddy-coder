#!/usr/bin/env bash
# ci-profile.sh — the cargo profile a CI run builds and tests with, decided once by the build gate.
#
# Reads EVENT (github.event_name) and REF (github.ref); prints one line for $GITHUB_OUTPUT:
#
#   profile=release   a push to master, or a manual dispatch on master
#   profile=debug     everything else: pull requests, #forcebuild dispatches on PR branches, other refs
#
# The value is also the `target/` subdirectory the profile builds into.
# See docs/dev/guides/ci.md § Master builds release (#snapshot 2/4).
set -euo pipefail

: "${EVENT:?EVENT must be set to the GitHub event name}"
: "${REF:?REF must be set to the Git ref}"

if [ "$REF" = "refs/heads/master" ] && { [ "$EVENT" = "push" ] || [ "$EVENT" = "workflow_dispatch" ]; }; then
  echo "profile=release"
else
  echo "profile=debug"
fi
