#!/usr/bin/env bash
# Prove that binaries start on another Linux: the system's loader, no RPATH, an old enough glibc.
#
#   scripts/check-portable-binary.sh --glibc-max 2.35 <binary>...
#
# Reads each file with `readelf`. Prints the highest glibc version any of them needs on stdout
# (`2.25`), which the packages declare as their floor. Every fault of every binary goes to stderr,
# one line each: `<file>: <what>`.
#
# Exit status: 0 all portable; 1 a fault; 2 a wrong argument.
set -euo pipefail

# TODO(snapshot-packages): implement
echo "check-portable-binary: not implemented" >&2
exit 70
