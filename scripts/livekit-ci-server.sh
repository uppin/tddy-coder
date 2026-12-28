#!/usr/bin/env bash
# One pinned LiveKit server for one test run.
#
#   scripts/livekit-ci-server.sh start   start it, wait for its API, export LIVEKIT_TESTKIT_WS_URL
#   scripts/livekit-ci-server.sh stop    remove it (safe to run twice, and when `start` failed)
#
# Any number of runs may hold a server at the same time on one host: each start draws ports of its own.
#
# $GITHUB_ENV names the run's environment file, the same one for `start` and `stop`. `start` appends two lines:
#
#   LIVEKIT_CI_CONTAINER_ID=<id>                    what this run created, and the only thing `stop` removes
#   LIVEKIT_TESTKIT_WS_URL=ws://127.0.0.1:PORT      how the tests find the server: `LiveKitTestkit::start()`
#                                                   reuses it instead of launching its own
#
# The id is recorded before the container starts, so a start that is interrupted is cleaned up as well. A run that
# recorded nothing removes nothing: a server another run started is never touched.
#
# Each of the three ports (signalling, ICE/TCP, ICE/UDP) is published on the SAME number inside and outside the
# container, because LiveKit embeds its container ports in ICE candidates. A block that is taken draws another.
#
# The image reference is read from .config/livekit-server.image, the single place it is pinned; the
# testkit compiles the same file in. LIVEKIT_CI_READY_TIMEOUT_SECS bounds the wait for the API.
set -euo pipefail

SCRIPTS="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/dev-livekit.sh
source "$SCRIPTS/dev-livekit.sh" # draw_livekit_port_block

CONTAINER_KEY="LIVEKIT_CI_CONTAINER_ID"
READY_TIMEOUT_SECS="${LIVEKIT_CI_READY_TIMEOUT_SECS:-60}"
IMAGE="$(tr -d '[:space:]' <"$SCRIPTS/../.config/livekit-server.image")"

: "${GITHUB_ENV:?GITHUB_ENV must name the environment file of the run}"

is_taken() {
  case "$1" in
    *"port is already allocated"* | *"address already in use"* | *"is already in use by container"*) return 0 ;;
    *) return 1 ;;
  esac
}

# Create and start the container on the block at $1. Sets CONTAINER_ID, or START_ERROR to Docker's message.
start_on() {
  local ws="$1" tcp=$(($1 + 1)) udp=$(($1 + 2))
  if ! CONTAINER_ID="$(docker create --rm --name "tddy-livekit-ci-${ws}" \
    -p "${ws}:${ws}" -p "${tcp}:${tcp}" -p "${udp}:${udp}/udp" \
    -e "UDP_PORT=${udp}" \
    "${IMAGE}" \
    --dev --bind 0.0.0.0 --node-ip 127.0.0.1 \
    --config-body "$(printf 'port: %s\nrtc:\n  tcp_port: %s\n' "${ws}" "${tcp}")" 2>"$errors")"; then
    START_ERROR="$(<"$errors")"
    return 1
  fi
  echo "${CONTAINER_KEY}=${CONTAINER_ID}" >>"${GITHUB_ENV}"
  if ! START_ERROR="$(docker start "${CONTAINER_ID}" 2>&1 >/dev/null)"; then
    stop
    return 1
  fi
}

start() {
  local attempt taken_ports="" port="" ws_url http_url deadline
  errors="$(mktemp "${TMPDIR:-/tmp}/livekit-ci-server.XXXXXX")"
  trap 'rm -f "$errors"' EXIT

  echo "LiveKit image: ${IMAGE}" >&2
  for ((attempt = 0; attempt < DEV_LIVEKIT_PORT_ATTEMPTS; attempt++)); do
    draw_livekit_port_block "$taken_ports"
    if start_on "$DEV_LIVEKIT_BLOCK"; then
      port="$DEV_LIVEKIT_BLOCK"
      break
    fi
    if ! is_taken "$START_ERROR"; then
      echo "could not start the LiveKit container (${IMAGE}): ${START_ERROR}" >&2
      exit 1
    fi
    echo "LiveKit ports ${DEV_LIVEKIT_BLOCK}-$((DEV_LIVEKIT_BLOCK + 2)) are taken; drawing another block" >&2
    taken_ports+=" $DEV_LIVEKIT_BLOCK $((DEV_LIVEKIT_BLOCK + 1)) $((DEV_LIVEKIT_BLOCK + 2))"
  done
  if [[ -z "$port" ]]; then
    echo "no free LiveKit port block after ${DEV_LIVEKIT_PORT_ATTEMPTS} draws" >&2
    exit 1
  fi
  echo "LiveKit digest: $(docker image inspect --format '{{index .RepoDigests 0}}' "${IMAGE}")" >&2

  # An unauthenticated Twirp call is answered (401) once the API is serving; a refused connection
  # makes curl fail. Any HTTP answer from the Twirp route proves the API stack is up.
  ws_url="ws://127.0.0.1:${port}"
  http_url="http://127.0.0.1:${port}"
  deadline=$((SECONDS + READY_TIMEOUT_SECS))
  until curl -s -o /dev/null -X POST -H 'Content-Type: application/json' -d '{}' \
    "${http_url}/twirp/livekit.RoomService/ListRooms"; do
    if ((SECONDS >= deadline)); then
      echo "LiveKit API at ${http_url} did not answer within ${READY_TIMEOUT_SECS}s" >&2
      docker logs "${CONTAINER_ID}" >&2 || true
      stop
      exit 1
    fi
    sleep 1
  done

  echo "LIVEKIT_TESTKIT_WS_URL=${ws_url}" >>"${GITHUB_ENV}"
  echo "LiveKit server ready at ${ws_url}" >&2
}

# Remove the containers this run recorded, each by its id.
stop() {
  local id output failed=0
  for id in $(sed -n "s/^${CONTAINER_KEY}=//p" "${GITHUB_ENV}"); do
    if ! output="$(docker rm -f "${id}" 2>&1)"; then
      # Already gone is the goal state, not an error; anything else is. `--rm` may be removing it right now.
      if [[ "${output}" != *"No such container"* && "${output}" != *"is already in progress"* ]]; then
        echo "${output}" >&2
        failed=1
      fi
    fi
  done
  return "$failed"
}

case "${1:-}" in
  start) start ;;
  stop) stop ;;
  *)
    echo "usage: $0 start|stop" >&2
    exit 2
    ;;
esac
