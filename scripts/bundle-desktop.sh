#!/usr/bin/env bash
# Wrap a built tddy-desktop binary in its installable bundles. Compiles nothing.
#
#   scripts/bundle-desktop.sh --binary <file> --bundles app|dmg|deb|appimage[,…] --out target/release/bundle
#
# <file> is the production binary, //packages/tddy-desktop/src-tauri:tddy-desktop-production, which embeds
# packages/tddy-web/dist. A development binary is refused: it bundles and installs, and then shows a
# blank window because it looks for a Vite server. Bundles land where `tauri build` put them:
# <out>/macos/*.app, <out>/dmg/*.dmg, <out>/deb/*.deb, <out>/appimage/*.AppImage.
#
# Exit status: 0 every bundle written; 1 a bundle failed or the binary is a development one; 2 a wrong argument.
set -euo pipefail

# TODO(desktop-bundle): implement
echo "bundle-desktop: not implemented" >&2
exit 70
