#!/bin/sh
# Delete the Bazel caches nobody needs any more. The worst case of a deletion is a cache miss.
#
#   release <worktree>   delete the output base of a worktree that was removed or cleared, stopping its
#                        idle Bazel server first; a running build is left alone
#   sweep                delete every output base whose workspace is gone and which no server uses
#   trim                 delete the shared disk cache's entries unused for longer than the maximum age;
#                        when it is over its size limit, also the least recently used ones, down to
#                        what the last 10 minutes used
#   gc                   sweep, then trim
#   watch                gc now and every five minutes, until stopped
#
#   TDDY_BAZEL_DISK_CACHE                 the disk cache (default ~/.cache/bazel-disk-cache, as .bazelrc)
#   TDDY_BAZEL_DISK_CACHE_MAX_AGE_HOURS   its maximum age (default 48)
#   TDDY_BAZEL_DISK_CACHE_MAX_SIZE_MB     its size limit (default 20480, the 20 GB of .bazelrc)
#   TDDY_BAZEL_FREE_DISK_FLOOR_GB         free space below which only entries used in the last
#                                         10 minutes stay (default 20; 0 turns the floor off)
#
# POSIX sh, for Linux and macOS: the daemon sends this file to `sh -s` on machines that have no
# checkout and no tddy binary. The repository cache (downloads) is never touched.
set -u

: "${HOME:?names no home directory, so no Bazel cache can be found}"
# A daemon's, and a non-login ssh shell's, PATH may miss the places bazel is installed in.
PATH="$PATH:$HOME/.local/bin:/usr/local/bin:/opt/homebrew/bin"

WATCH_INTERVAL_SECS=300
IN_USE_MINUTES=10
SERVER_STOP_SECS=10
EXPUNGED=.tddy-expunged

say() { printf 'bazel-cache-gc: %s\n' "$*"; }
die() {
  printf 'bazel-cache-gc: %s\n' "$*" >&2
  exit 2
}

# whole_number <setting> <value>
whole_number() {
  case "$2" in
    '' | *[!0-9]*) die "$1 must be a whole number, not '$2'" ;;
  esac
}

# Where Bazel keeps its output user roots (`_bazel_<user>`) on this platform.
output_root() {
  case "$(uname -s)" in
    Darwin) printf '%s\n' "$HOME/Library/Caches/bazel" ;;
    *) printf '%s\n' "${XDG_CACHE_HOME:-$HOME/.cache}/bazel" ;;
  esac
}

# Whether nothing is at <path>, and that can be told: its nearest existing ancestor is searchable. A
# path behind a directory this user may not search is not gone.
is_gone() {
  [ ! -e "$1" ] || return 1
  ancestor=$(dirname -- "$1")
  while [ ! -e "$ancestor" ]; do ancestor=$(dirname -- "$ancestor"); done
  [ -d "$ancestor" ] && [ -x "$ancestor" ]
}

# Whether a Bazel server runs on output base <base>. Its pid file outlives it, so the process must
# name this output base. A `ps` that cannot answer counts as a running server.
server_runs_on() {
  pid=$(cat "$1/server/server.pid.txt" 2>/dev/null) || return 1
  [ -n "$pid" ] || return 1
  command=$(ps -ww -o command= -p "$pid" 2>/dev/null)
  asked=$?
  if [ -z "$command" ]; then
    [ "$asked" -ne 1 ]
    return
  fi
  case "$command " in
    *" --output_base="*"/${1##*/} "*) return 0 ;;
    *) return 1 ;;
  esac
}

# Stop the idle Bazel server on <base>. Fails when it is building, or when no bazel can be run.
stop_server_on() {
  bazel=$(command -v bazel || command -v bazelisk) || return 1
  # The server's own version: bazelisk would otherwise fetch the newest one, outside a workspace.
  version=$(cat "$1/install/build-label.txt" 2>/dev/null)
  # A shutdown carries the startup options its server was started with, so the client stops the
  # running server instead of starting a new one beside it, and reads no bazelrc of the host. The
  # option is spelled in two shell words here: bazel-run.sh is the only script of the repository
  # that starts Bazel, and this script cannot go through it — the daemon also sends it to machines
  # with no checkout.
  (
    cd / || exit 1
    [ -z "$version" ] || export USE_BAZEL_VERSION="$version"
    "$bazel" --nohome'_rc' --output_base="$1" --noblock_for_lock shutdown
  ) </dev/null >/dev/null 2>&1 || return 1 # its stdin would be this script, under `sh -s`
  waited=0
  while server_runs_on "$1"; do
    [ "$waited" -lt "$SERVER_STOP_SECS" ] || return 1
    sleep 1
    waited=$((waited + 1))
  done
}

# Delete directory <dir>, whatever Bazel made read-only in it. Only directories change mode: a file
# may be a hard link shared with another cache.
delete_tree() {
  find "$1" -type d ! -perm -700 -exec chmod u+rwx {} + 2>/dev/null
  rm -rf -- "$1" 2>/dev/null
  [ ! -e "$1" ] || say "could not delete all of $1"
}

# Move output base <base> out of Bazel's way, so that a build starting now gets a fresh one and an
# interrupted deletion can be told from an output base in use. Sets `expunged` to its new name.
set_aside() {
  expunged="$1$EXPUNGED.$$"
  mv -- "$1" "$expunged"
}

is_set_aside() {
  case "${1##*/}" in
    *"$EXPUNGED".*) return 0 ;;
    *) return 1 ;;
  esac
}

release() {
  worktree=${1%/}
  # Bazel records the resolved path. The worktree itself may be gone, so its parent is resolved.
  resolved=$(cd "$(dirname -- "$worktree")" 2>/dev/null && pwd -P)/${worktree##*/}
  for marker in "$(output_root)"/_bazel_*/*/DO_NOT_BUILD_HERE; do
    base=${marker%/*}
    [ -f "$marker" ] && ! is_set_aside "$base" || continue
    workspace=$(cat "$marker")
    [ "$workspace" = "$worktree" ] || [ "$workspace" = "$resolved" ] || continue
    if server_runs_on "$base" && ! stop_server_on "$base"; then
      say "kept $base: its Bazel server is building or cannot be stopped"
      continue
    fi
    set_aside "$base" || continue
    say "deleting $base, the output base of $worktree"
    # In the background: it can hold tens of gigabytes, and the caller waits for this script.
    (
      trap '' HUP
      delete_tree "$expunged"
    ) </dev/null >/dev/null 2>&1 &
  done
}

sweep() {
  for base in "$(output_root)"/_bazel_*/*"$EXPUNGED".*; do
    [ -d "$base" ] || continue
    say "finishing the deletion of $base"
    delete_tree "$base"
  done
  for marker in "$(output_root)"/_bazel_*/*/DO_NOT_BUILD_HERE; do
    base=${marker%/*}
    [ -f "$marker" ] && ! is_set_aside "$base" || continue
    workspace=$(cat "$marker")
    case "$workspace" in /*) ;; *) continue ;; esac
    is_gone "$workspace" || continue
    if server_runs_on "$base"; then
      say "kept $base for now: $workspace is gone, but a Bazel server still runs on it"
      continue
    fi
    set_aside "$base" || continue
    say "deleting $base: $workspace is gone"
    delete_tree "$expunged"
  done
}

# Delete from <cache> every file of `ac`, `cas` and `tmp` not used for <minutes>. `gc/` holds the
# lock of Bazel's own collection and stays.
delete_older_than() {
  cache=$1
  minutes=$2
  for part in ac cas tmp; do
    [ ! -d "$cache/$part" ] || find "$cache/$part" -type f -mmin "+$minutes" -delete 2>/dev/null
  done
}

# The megabytes <cache>'s `ac`, `cas` and `tmp` take on disk.
cache_mb() {
  total=0
  for part in ac cas tmp; do
    [ -d "$1/$part" ] || continue
    size=$(du -sk "$1/$part" 2>/dev/null | awk '{print $1}')
    [ -n "$size" ] || size=0
    total=$((total + size))
  done
  printf '%s\n' "$((total / 1024))"
}

# Lower the maximum age, <applied> minutes so far, step by step until <cache> fits <limit> MB. What the
# last $IN_USE_MINUTES minutes used stays: a cache that is still too large then is reported, not an error.
trim_to_size() {
  cache=$1
  limit=$2
  applied=$3
  said=
  for step in 1440 720 360 180 90 45 20 "$IN_USE_MINUTES"; do
    [ "$step" -lt "$applied" ] || continue
    [ "$(cache_mb "$cache")" -gt "$limit" ] || return 0
    if [ -z "$said" ]; then
      say "the disk cache is over its $limit MB size limit: deleting the least recently used entries"
      said=1
    fi
    delete_older_than "$cache" "$step"
    applied=$step
  done
  if [ "$(cache_mb "$cache")" -gt "$limit" ]; then
    say "the disk cache still takes more than its $limit MB size limit: what the last $IN_USE_MINUTES minutes used stays"
  fi
}

trim() {
  cache=${TDDY_BAZEL_DISK_CACHE:-$HOME/.cache/bazel-disk-cache}
  [ -d "$cache/ac" ] && [ -d "$cache/cas" ] || return 0
  minutes=$((max_age_hours * 60))
  free_gb=$(df -Pk "$cache" | awk 'NR == 2 { print int($4 / 1048576) }')
  if [ -n "$free_gb" ] && [ "$free_gb" -lt "$floor_gb" ]; then
    say "$free_gb GB free, under the $floor_gb GB floor: keeping only what the last $IN_USE_MINUTES minutes used"
    minutes=$IN_USE_MINUTES
  fi
  delete_older_than "$cache" "$minutes"
  trim_to_size "$cache" "$max_size_mb" "$minutes"
  return 0
}

max_age_hours=${TDDY_BAZEL_DISK_CACHE_MAX_AGE_HOURS:-48}
floor_gb=${TDDY_BAZEL_FREE_DISK_FLOOR_GB:-20}
max_size_mb=${TDDY_BAZEL_DISK_CACHE_MAX_SIZE_MB:-20480}
whole_number TDDY_BAZEL_DISK_CACHE_MAX_AGE_HOURS "$max_age_hours"
whole_number TDDY_BAZEL_FREE_DISK_FLOOR_GB "$floor_gb"
whole_number TDDY_BAZEL_DISK_CACHE_MAX_SIZE_MB "$max_size_mb"
[ "$max_age_hours" -gt 0 ] || die "TDDY_BAZEL_DISK_CACHE_MAX_AGE_HOURS must be at least 1"
[ "$max_size_mb" -gt 0 ] || die "TDDY_BAZEL_DISK_CACHE_MAX_SIZE_MB must be at least 1"

usage="usage: bazel-cache-gc.sh release <worktree> | sweep | trim | gc | watch"
case "${1-}" in
  release)
    case "${2-}" in /*) ;; *) die "release needs the worktree's absolute path" ;; esac
    release "$2"
    ;;
  sweep) sweep ;;
  trim) trim ;;
  gc)
    sweep
    trim
    ;;
  watch)
    while :; do
      sweep
      trim
      sleep "$WATCH_INTERVAL_SECS"
    done
    ;;
  *) die "$usage" ;;
esac
