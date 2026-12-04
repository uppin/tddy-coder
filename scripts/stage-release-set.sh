#!/usr/bin/env bash
# stage-release-set.sh — stage exactly the binary set ./install ships, plus tddy-supervisor.
#
# Usage: stage-release-set.sh <profile-dir> <out-dir>
#
#   INSTALL_SCRIPT  the install script to read INSTALLED_BINARIES from (default: ./install)
#
# The shipped set is read from install's INSTALLED_BINARIES — never restated here — plus
# tddy-supervisor, which install adds for its --systemd mode and the release ships beside the
# clients. Every binary is copied out of the profile directory (target/<profile>) into the output
# directory with mode 0755. A binary the profile directory lacks is an error naming every missing
# one; binaries install does not ship are ignored.
#
# See docs/dev/guides/ci.md § Master builds release (#snapshot 2/4).
set -euo pipefail

usage() {
  echo "usage: stage-release-set.sh <profile-dir> <out-dir>" >&2
  exit 2
}

[ $# -eq 2 ] || usage
profile_dir="$1"
out_dir="$2"
install_script="${INSTALL_SCRIPT:-./install}"

[ -d "$profile_dir" ] || { echo "stage-release-set: not a directory: $profile_dir" >&2; exit 2; }
[ -f "$install_script" ] || { echo "stage-release-set: not a file: $install_script" >&2; exit 2; }
mkdir -p "$out_dir"

# The array assignment lines are evaluated in order; the conditional lines that prepend
# tddy-supervisor around them (install's want_supervisor, the test stand-ins' want_systemd) are
# ignored — the supervisor is appended unconditionally below.
assignments=$(grep -E '^[[:space:]]*INSTALLED_BINARIES=' "$install_script") || {
  echo "stage-release-set: no INSTALLED_BINARIES assignment in $install_script" >&2
  exit 1
}
eval "$assignments"

# One set, no duplicates: a second tddy-supervisor is the same binary staged twice.
shipped=$(printf '%s\n' "${INSTALLED_BINARIES[@]}" tddy-supervisor | sort -u)

missing=()
for name in $shipped; do
  if [ ! -f "$profile_dir/$name" ]; then
    missing+=("$name")
  fi
done
if [ ${#missing[@]} -gt 0 ]; then
  echo "stage-release-set: missing from $profile_dir: ${missing[*]}" >&2
  exit 1
fi

for name in $shipped; do
  install -m 0755 "$profile_dir/$name" "$out_dir/$name"
done
