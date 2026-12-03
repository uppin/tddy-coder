#!/usr/bin/env bash
# stage-release-set.sh <profile dir> <out dir> — copy the shipped release set out of a cargo profile
# directory, for upload as the `tddy-release-<triple>` artifact.
#
# The set is `./install`'s INSTALLED_BINARIES plus tddy-supervisor (which install adds under
# --systemd), read from the script itself so this list can never drift from what install requires.
# INSTALL_SCRIPT overrides which install is read (tests point it at a stand-in).
# Every staged file is 0755. A binary the profile directory lacks fails the run, naming each one.
# See docs/dev/guides/ci.md § Master builds release (#snapshot 2/4).
set -euo pipefail

echo "stage-release-set: not implemented" >&2
exit 1
