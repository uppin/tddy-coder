#!/usr/bin/env bash
# Prove that binaries start on another Linux: the system's loader, no RPATH, an old enough glibc.
#
#   scripts/check-portable-binary.sh --glibc-max 2.31 <binary>...
#
# Reads each file with `readelf`, for x86_64 and aarch64 alike, and rewrites nothing. Prints the
# highest glibc version any of them needs on stdout (`2.25`), which the packages declare as their
# floor. Every fault of every binary goes to stderr, one line each: `<file>: <what>`. A file that
# cannot be read, or that offers nothing to judge, is a fault.
#
# Exit status: 0 all portable; 1 a fault; 2 a wrong argument, or no `readelf`.
set -euo pipefail

usage() {
  echo "usage: check-portable-binary.sh --glibc-max <version> <binary>..." >&2
  exit 2
}

glibc_max=""
binaries=()
while [ $# -gt 0 ]; do
  case "$1" in
    --glibc-max) [ $# -ge 2 ] || usage; glibc_max="$2"; shift 2 ;;
    -*) usage ;;
    *) binaries+=("$1"); shift ;;
  esac
done
[[ "$glibc_max" =~ ^[0-9]+(\.[0-9]+)+$ ]] || usage
[ ${#binaries[@]} -gt 0 ] || usage
command -v readelf > /dev/null || {
  echo "check-portable-binary: readelf not found (it comes with binutils)" >&2
  exit 2
}

faults=0
fault() {
  echo "$binary: $1" >&2
  faults=1
}

# Versions compare as numbers, component by component: 2.9 is older than 2.25.
newest() {
  printf '%s\n' "$@" | sort -V | tail -n 1
}

floor=""
for binary in "${binaries[@]}"; do
  if [ ! -f "$binary" ]; then
    fault "no such file"
    continue
  fi
  if ! report="$(LC_ALL=C readelf -W -l -d -V "$binary" 2>&1)"; then
    fault "readelf cannot read it: ${report%%$'\n'*}"
    continue
  fi

  loader="$(sed -n 's/.*\[Requesting program interpreter: \(.*\)\].*/\1/p' <<< "$report")"
  case "$loader" in
    /lib64/ld-linux-x86-64.so.2 | /lib/ld-linux-aarch64.so.1) ;;
    "") fault "no program interpreter: not a dynamically linked executable" ;;
    *) fault "its loader is not the system's: $loader" ;;
  esac

  while IFS= read -r path; do
    [ -z "$path" ] || fault "has a library search path of its own: $path"
  done <<< "$(sed -nE 's/.*\((RPATH|RUNPATH)\).*\[(.*)\].*/\2/p' <<< "$report")"

  while IFS= read -r library; do
    [ -z "$library" ] || fault "names a library by its path: $library"
  done <<< "$(sed -nE 's/.*\(NEEDED\).*\[(.*\/.*)\].*/\1/p' <<< "$report")"

  versions="$(sed -n 's/.*Name: GLIBC_\([^ ]*\).*/\1/p' <<< "$report")"
  if [ -z "$versions" ]; then
    fault "no versioned glibc symbol: its glibc floor cannot be measured"
    continue
  fi
  needed=""
  while IFS= read -r version; do
    if [[ "$version" =~ ^[0-9]+(\.[0-9]+)+$ ]]; then
      needed="$(newest ${needed:+"$needed"} "$version")"
    else
      # GLIBC_ABI_DT_RELR needs 2.36; GLIBC_PRIVATE binds to the one glibc it was linked against.
      fault "needs GLIBC_$version, which is not a release this check can allow"
    fi
  done <<< "$versions"

  [ -n "$needed" ] || continue
  if [ "$needed" != "$glibc_max" ] && [ "$(newest "$needed" "$glibc_max")" = "$needed" ]; then
    fault "needs glibc $needed, newer than $glibc_max"
  fi
  floor="$(newest ${floor:+"$floor"} "$needed")"
done

[ "$faults" -eq 0 ] || exit 1
echo "$floor"
