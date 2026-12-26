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
# The Linux AppImage is assembled with linuxdeploy and its GTK plugin, downloaded on first use from
# the releases tauri's own bundler fetches (tauri-apps/binary-releases), cached under <out>/.tools.
# Run inside a container or on a runner without FUSE, linuxdeploy is given APPIMAGE_EXTRACT_AND_RUN=1,
# as the Snapshot desktop jobs do.
#
# Exit status: 0 every bundle written; 1 a bundle failed or the binary is a development one; 2 a wrong argument.
set -euo pipefail

usage() {
  echo "usage: scripts/bundle-desktop.sh --binary <file> --bundles app|dmg|deb|appimage[,…] --out <dir>" >&2
}

REFUSE_KINDS="app dmg deb appimage"

APP_NAME="Tddy Desktop"
APP_IDENTIFIER="dev.tddy.desktop"
BINARY_NAME="tddy-desktop"
# tauri.conf.json: the one place the product name, identifier and version live (`bundle-desktop.test.ts`
# and `install` read the same file's facts through the bundles this script writes).
CONFIG="$(cd "$(dirname "${BASH_SOURCE[0]}")/../packages/tddy-desktop/src-tauri" && pwd)/tauri.conf.json"

refuse() {
  echo "bundle-desktop: $1" >&2
  exit 2
}

binary=""
bundles=""
out=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --binary) [[ $# -ge 2 ]] || refuse "$1 needs a value"; binary="$2"; shift 2 ;;
    --bundles) [[ $# -ge 2 ]] || refuse "$1 needs a value"; bundles="$2"; shift 2 ;;
    --out) [[ $# -ge 2 ]] || refuse "$1 needs a value"; out="$2"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) refuse "unknown argument: $1" ;;
  esac
done

[[ -n "$binary" && -n "$bundles" && -n "$out" ]] || { usage; exit 2; }

# Every bundle kind is checked before anything is written, so a mistyped list fails the run rather
# than leaving a half-bunched output directory behind.
kinds=()
IFS=',' read -ra kinds <<<"$bundles"
for kind in ${kinds[@]+"${kinds[@]}"}; do
  case " $REFUSE_KINDS " in
    *" $kind "*) ;;
    *) refuse "unknown bundle kind: $kind (known: $REFUSE_KINDS)" ;;
  esac
done
[[ ${#kinds[@]} -gt 0 ]] || refuse "--bundles names no kind (known: $REFUSE_KINDS)"

[[ -f "$binary" ]] || refuse "--binary names no file: $binary"

# The production target compiles `tddy-desktop-mode=production` into its startup log line; a
# development binary carries `=development` (or no marker at all) and is refused here, before the
# output directory exists: such a bundle builds and installs, and then shows a blank window.
if ! grep -aq "tddy-desktop-mode=production" "$binary"; then
  echo "bundle-desktop: refusing a development binary: $binary" >&2
  echo "bundle-desktop: a development binary loads a Vite dev server and would show a blank window;" >&2
  echo "bundle-desktop: bundle the production target (//packages/tddy-desktop/src-tauri:tddy-desktop-production)" >&2
  exit 1
fi

config_value() {
  # One double-quoted string value of the config's JSON, matched on `"name":` — the config has no
  # nested duplicate keys for the three this reads.
  sed -n 's/.*"'"$1"'"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$CONFIG" | head -n 1
}

APP_VERSION="$(config_value version)"
[[ -n "$APP_VERSION" ]] || refuse "no version in $CONFIG"

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) deb_arch=amd64 appimage_arch=x86_64 ;;
  Linux-aarch64) deb_arch=arm64 appimage_arch=aarch64 ;;
  Darwin-arm64) deb_arch=arm64 appimage_arch=aarch64 ;;
  Darwin-x86_64) deb_arch=amd64 appimage_arch=x86_64 ;;
  *) refuse "unsupported platform: $(uname -s)-$(uname -m)" ;;
esac

copy_binary() { # <destination>
  mkdir -p "$(dirname "$1")"
  # A copy, mode 755 — never a rewrite of the input, and never a link: the installed app must be
  # byte-identical to the binary it was given.
  cp "$binary" "$1"
  chmod 755 "$1"
}

# Fetch linuxdeploy, its AppRun and the GTK plugin, the three tools tauri's own bundler fetches
# (tauri-apps/binary-releases) and embeds, cached under the output directory so a second run pays
# no download. Pinned to the tauri tag whose bundler this script mirrors (the tag of the tauri
# crate this repository pins).
LINUXDEPLOY_TAURI_TAG="tauri-v2.12.5"

linuxdeploy_appimage() { # <tools dir> → the linuxdeploy path on stdout
  local tools="$1"
  local linuxdeploy="$tools/linuxdeploy-$appimage_arch.AppImage"
  local apprun="$tools/AppRun-$appimage_arch"
  local plugin="$tools/linuxdeploy-plugin-gtk.sh"
  if [[ ! -f "$linuxdeploy" ]]; then
    curl -sSfL -o "$linuxdeploy" \
      "https://github.com/tauri-apps/binary-releases/releases/download/linuxdeploy/linuxdeploy-$appimage_arch.AppImage"
    chmod 755 "$linuxdeploy"
  fi
  if [[ ! -f "$apprun" ]]; then
    curl -sSfL -o "$apprun" \
      "https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-$appimage_arch"
    chmod 755 "$apprun"
  fi
  if [[ ! -f "$plugin" ]]; then
    curl -sSfL -o "$plugin" \
      "https://raw.githubusercontent.com/tauri-apps/tauri/$LINUXDEPLOY_TAURI_TAG/crates/tauri-bundler/src/bundle/linux/appimage/linuxdeploy-plugin-gtk.sh"
    chmod 755 "$plugin"
  fi
  echo "$linuxdeploy"
}

write_desktop_entry() { # <directory>
  mkdir -p "$1"
  cat >"$1/$BINARY_NAME.desktop" <<EOF
[Desktop Entry]
Categories=Development
Exec=$BINARY_NAME
StartupWMClass=$BINARY_NAME
Icon=$BINARY_NAME
Name=$APP_NAME
Terminal=false
Type=Application
EOF
}

copy_icons() { # <hicolor directory>
  # The PNGs of tauri.conf.json's icon list, each at the size its file name carries (the way
  # tauri's bundler sizes them from the image itself). 128x128@2x is a retina icon: 256x256@2.
  local src
  for src in "$(dirname "$CONFIG")"/icons/*.png; do
    case "$(basename "$src")" in
      32x32.png) dir="$1/32x32/apps" ;;
      128x128.png) dir="$1/128x128/apps" ;;
      128x128@2x.png) dir="$1/256x256@2/apps" ;;
      *) continue ;;
    esac
    mkdir -p "$dir"
    cp "$src" "$dir/$BINARY_NAME.png"
  done
}

mkdir -p "$out"
status=0

for kind in ${kinds[@]+"${kinds[@]}"}; do
  case "$kind" in
    deb)
      echo "bundle-desktop: building the .deb ($deb_arch)"
      staging="$(mktemp -d "${TMPDIR:-/tmp}/bundle-desktop-deb.XXXXXX")"
      data="$staging/data"
      copy_binary "$data/usr/bin/$BINARY_NAME"
      write_desktop_entry "$data/usr/share/applications"
      copy_icons "$data/usr/share/icons/hicolor"
      mkdir -p "$data/DEBIAN" "$out/deb"
      {
        echo "Package: $BINARY_NAME"
        echo "Version: $APP_VERSION"
        echo "Architecture: $deb_arch"
        echo "Installed-Size: $(du -sk "$data" | cut -f1)"
        echo "Maintainer: Tddy <tddy@tddy.dev>"
        echo "Section: devel"
        echo "Priority: optional"
        echo "Description: Tddy Desktop — the tddy-coder dashboard and its daemon in one app"
      } >"$data/DEBIAN/control"
      if ! dpkg-deb --build --root-owner-group "$data" \
          "$out/deb/$APP_NAME"_"$APP_VERSION"_"$deb_arch".deb; then
        echo "bundle-desktop: dpkg-deb failed" >&2
        status=1
      fi
      rm -rf "$staging"
      ;;
    app)
      echo "bundle-desktop: building the .app"
      app="$out/macos/$APP_NAME.app"
      rm -rf "$app"
      mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
      copy_binary "$app/Contents/MacOS/$BINARY_NAME"
      cp "$(dirname "$CONFIG")"/icons/icon.icns "$app/Contents/Resources/icon.icns"
      cat >"$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$APP_NAME</string>
  <key>CFBundleDisplayName</key><string>$APP_NAME</string>
  <key>CFBundleIdentifier</key><string>$APP_IDENTIFIER</string>
  <key>CFBundleExecutable</key><string>$BINARY_NAME</string>
  <key>CFBundleShortVersionString</key><string>$APP_VERSION</string>
  <key>CFBundleVersion</key><string>$APP_VERSION</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
      ;;
    dmg)
      echo "bundle-desktop: building the .dmg"
      # The .dmg wraps the .app this run (or a previous one) wrote.
      app="$out/macos/$APP_NAME.app"
      if [[ ! -d "$app" ]]; then
        echo "bundle-desktop: the dmg wraps $app, which does not exist; ask for the app bundle too" >&2
        status=1
        continue
      fi
      mkdir -p "$out/dmg"
      if ! hdiutil create -srcfolder "$app" -volname "$APP_NAME" -format UDZO -ov \
          "$out/dmg/$APP_NAME"_"$APP_VERSION"_"$deb_arch".dmg; then
        echo "bundle-desktop: hdiutil failed" >&2
        status=1
      fi
      ;;
    appimage)
      echo "bundle-desktop: building the AppImage ($appimage_arch)"
      tools="$out/.tools"
      mkdir -p "$tools"
      appimage="$(linuxdeploy_appimage "$tools")" || { status=1; continue; }
      appdir="$out/appimage/$APP_NAME.AppDir"
      rm -rf "$appdir"
      mkdir -p "$appdir"
      copy_binary "$appdir/usr/bin/$BINARY_NAME"
      write_desktop_entry "$appdir/usr/share/applications"
      copy_icons "$appdir/usr/share/icons/hicolor"
      # AppRun, the larger icon and the two symlinks the AppImage runtime expects, exactly as
      # tauri's bundler assembles them before handing the AppDir to linuxdeploy.
      cp "$tools/AppRun-$appimage_arch" "$appdir/AppRun"
      chmod 755 "$appdir/AppRun"
      largest="$(find "$appdir/usr/share/icons/hicolor" -name "$BINARY_NAME.png" | sort -V | tail -n 1)"
      cp "$largest" "$appdir/$APP_NAME.png"
      ln -sf "$APP_NAME.png" "$appdir/.DirIcon"
      ln -sf "usr/share/applications/$BINARY_NAME.desktop" "$appdir/$BINARY_NAME.desktop"
      mkdir -p "$out/appimage"
      # A runner has no FUSE loopback; APPIMAGE_EXTRACT_AND_RUN makes linuxdeploy extract itself.
      # OUTPUT is the env the appimage output plugin reads, like tauri's bundler sets it.
      if ! env APPIMAGE_EXTRACT_AND_RUN=1 ARCH="$appimage_arch" \
          LINUXDEPLOY_PLUGIN_GTK_x86_64="$tools/linuxdeploy-plugin-gtk.sh" \
          OUTPUT="$out/appimage/$APP_NAME"_"$APP_VERSION"_"$appimage_arch".AppImage \
          "$appimage" --appimage-extract-and-run --verbosity 1 \
          --appdir "$appdir" --plugin gtk --output appimage; then
        echo "bundle-desktop: linuxdeploy failed" >&2
        status=1
      fi
      rm -rf "$appdir"
      ;;
  esac
done

exit "$status"
