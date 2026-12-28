#!/usr/bin/env bash
# Run the tests that need a LiveKit server, through Bazel, against one server.
#
#   scripts/bazel-livekit.sh [<bazel option>...] [<label>...]      default: every `livekit` test of bazel/acceptance/
#
# Arguments that start with `-` are options for Bazel, handed on before the `--`; the rest are the
# labels of the tests to run. With options and no label the default set still runs.
#
# LIVEKIT_TESTKIT_WS_URL names a running server, which is used and left running. Without it the script
# starts one of its own (scripts/livekit-ci-server.sh) and stops it on every exit, a failed run included.
# Runs in several worktrees at once do not touch each other's server.
#
# Exit status: Bazel's; 1 when no server answers.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

options=()
labels=()
while [[ $# -gt 0 ]]; do
  if [[ "$1" == -* ]]; then
    options+=("$1")
  else
    labels+=("$1")
  fi
  shift
done
if [[ ${#labels[@]} -eq 0 ]]; then
  # Every `livekit` test the acceptance lists name — the whole set, one shared server.
  while IFS= read -r label; do labels+=("$label"); done < <(
    awk '$1 == "nonhermetic-test" && $2 == "livekit" { print $3 }' "$ROOT"/bazel/acceptance/*.txt | sort -u
  )
fi
if [[ ${#labels[@]} -eq 0 ]]; then
  echo "bazel-livekit: no livekit test is named in bazel/acceptance/" >&2
  exit 1
fi

run_bazel() { "$ROOT/scripts/bazel-run.sh" "$@"; }

test_against() {
  run_bazel test ${options[@]+"${options[@]}"} --config=livekit --keep_going --test_arg=--show-output \
    --test_env="LIVEKIT_TESTKIT_WS_URL=$1" -- "${labels[@]}"
}

if [[ -n "${LIVEKIT_TESTKIT_WS_URL:-}" ]]; then
  # A server someone else started: use it, leave it running.
  test_against "$LIVEKIT_TESTKIT_WS_URL"
  exit
fi

# No server named: start one, and stop it on every exit, a failed run included. The server script
# exports the URL through $GITHUB_ENV; a temporary file stands in for the job's.
server_env="$(mktemp "${TMPDIR:-/tmp}/bazel-livekit-env.XXXXXX")"
cleanup() {
  local rc=$?
  if ! GITHUB_ENV="$server_env" "$ROOT/scripts/livekit-ci-server.sh" stop; then
    echo "bazel-livekit: stopping the server it started failed — a container may be left behind" >&2
  fi
  rm -f "$server_env"
  exit "$rc"
}
trap cleanup EXIT

GITHUB_ENV="$server_env" "$ROOT/scripts/livekit-ci-server.sh" start
url="$(sed -n 's/^LIVEKIT_TESTKIT_WS_URL=//p' "$server_env")"
if [[ -z "$url" ]]; then
  echo "bazel-livekit: scripts/livekit-ci-server.sh named no LiveKit server" >&2
  exit 1
fi

test_against "$url"
