#!/usr/bin/env bash
# package-deb.sh — build the tddy .deb from already-built inputs. The packaging half of publish.sh,
# shared with CI's snapshot packaging (#snapshot 3/4); publish.sh keeps the build and upload halves.
#
# Usage:
#   scripts/package-deb.sh --release-dir <dir> --web-dist <dir> --codex-acp <file> \
#                          --version <version> --arch <debian arch> --out <file.deb>
#
#   --release-dir  directory holding the release binaries; every name in ./install's
#                  INSTALLED_BINARIES must be present (INSTALL_SCRIPT overrides which install is read)
#   --web-dist     the built tddy-web bundle (must contain index.html)
#   --codex-acp    the codex-acp native binary for --arch
#
# Environment overrides (as publish.sh): PUBLISH_PKG_NAME, PUBLISH_MAINTAINER, PUBLISH_DEPENDS.
#
# Layout (unchanged from publish.sh):
#   /usr/bin/<INSTALLED_BINARIES…>, /usr/bin/codex-acp
#   /usr/share/tddy/web/...
#   /etc/tddy/daemon.yaml          (conffile, from daemon.yaml.production)
#   /lib/systemd/system/tddy-daemon.service
#
# Exits non-zero naming every missing input.
set -euo pipefail

echo "package-deb: not implemented" >&2
exit 1
