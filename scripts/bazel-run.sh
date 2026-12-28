#!/usr/bin/env bash
# Run Bazel on this repository the one way every script runs it: the committed Bazel version, an empty
# environment, a PATH with no nix directory, and no ~/.bazelrc.
#
#   scripts/bazel-run.sh build //packages/tddy-askpass
#
# TDDY_BAZEL names the launcher (a bazelisk or bazel) for a host that keeps it elsewhere.
# BAZEL_RUN_PASS lists, space separated, further variables of the caller that Bazel should see.
# Refused, like every Rust build, in a snapshot-mode worktree (./snapshot-mode).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# shellcheck source=../snapshot-mode
source "$ROOT/snapshot-mode"
if snapshot_sha="$(snapshot_mode_read_sha "$ROOT")"; then
  snapshot_mode_guard_error "$snapshot_sha"
  exit 1
fi
CLEAN_PATH=/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin

launcher="${TDDY_BAZEL:-}"
if [[ -z "$launcher" ]]; then
  launcher="$(PATH="$CLEAN_PATH" command -v bazel || PATH="$CLEAN_PATH" command -v bazelisk || true)"
fi
if [[ -z "$launcher" ]]; then
  echo "bazel-run: neither bazel nor bazelisk is on $CLEAN_PATH (see docs/dev/guides/bazel.md)" >&2
  exit 1
fi

passed=()
for name in ${BAZEL_RUN_PASS:-}; do
  [[ -n "${!name:-}" ]] && passed+=("$name=${!name}")
done

# The host's own Bazel settings (a private npm registry, scripts/bazel-host-registry.sh's). With
# --nohome_rc the user rc is skipped, and this names it in its place, read last so it wins over the
# workspace's.
rc_options=(--nohome_rc)
if [[ -f "$HOME/.config/bazel/tddy.bazelrc" ]]; then
  rc_options+=("--bazelrc=$HOME/.config/bazel/tddy.bazelrc")
fi

cd "$ROOT"
exec env -i \
  HOME="$HOME" \
  USER="${USER:-$(id -un)}" \
  LOGNAME="${LOGNAME:-$(id -un)}" \
  TMPDIR="${TMPDIR:-/tmp}" \
  TERM="${TERM:-dumb}" \
  PATH="$CLEAN_PATH" \
  USE_BAZEL_VERSION="$(tr -d '[:space:]' <"$ROOT/.bazelversion")" \
  ${passed[@]+"${passed[@]}"} \
  "$launcher" ${rc_options[@]+"${rc_options[@]}"} "$@"
