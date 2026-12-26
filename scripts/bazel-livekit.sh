#!/usr/bin/env bash
# Run the tests that need a LiveKit server, through Bazel, against one server.
#
#   scripts/bazel-livekit.sh [<label>...]      default: every `livekit` test of bazel/acceptance/
#
# LIVEKIT_TESTKIT_WS_URL names a running server, which is used and left running. Without it the script
# starts one with scripts/livekit-ci-server.sh and stops it on every exit, a failed run included.
#
# Exit status: Bazel's; 1 when no server answers.
set -euo pipefail

# TODO(livekit-tests): implement
echo "bazel-livekit: not implemented" >&2
exit 70
