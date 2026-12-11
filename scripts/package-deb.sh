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

usage() {
  echo "usage: package-deb.sh --release-dir <dir> --web-dist <dir> --codex-acp <file>" \
    "--version <version> --arch <debian arch> --out <file.deb>" >&2
  exit 2
}

release_dir="" web_dist="" codex_acp="" version="" arch="" out=""
while [ $# -gt 0 ]; do
  case "$1" in
    --release-dir) release_dir="$2"; shift 2 ;;
    --web-dist)    web_dist="$2";    shift 2 ;;
    --codex-acp)   codex_acp="$2";   shift 2 ;;
    --version)     version="$2";     shift 2 ;;
    --arch)        arch="$2";        shift 2 ;;
    --out)         out="$2";         shift 2 ;;
    *) echo "package-deb: unknown argument: $1" >&2; usage ;;
  esac
done
[ -n "$release_dir" ] && [ -n "$web_dist" ] && [ -n "$codex_acp" ] &&
  [ -n "$version" ] && [ -n "$arch" ] && [ -n "$out" ] || usage

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root_dir="$(cd "$script_dir/.." && pwd)"
install_script="${INSTALL_SCRIPT:-$root_dir/install}"

pkg_name="${PUBLISH_PKG_NAME:-tddy}"
maintainer="${PUBLISH_MAINTAINER:-tddy <ops@indrasius.lt>}"
depends="${PUBLISH_DEPENDS:-libc6}"

# The shipped set is read from install's INSTALLED_BINARIES — never restated here. Only the base
# assignment: install's conditional tddy-supervisor prepend (its --systemd mode) is not part of the
# .deb, matching the layout publish.sh has always produced; the snapshot tarball carries it.
[ -f "$install_script" ] || { echo "package-deb: no install script at $install_script (set INSTALL_SCRIPT)" >&2; exit 1; }
assignment="$(grep -m1 -E '^[[:space:]]*INSTALLED_BINARIES=' "$install_script")" || {
  echo "package-deb: no INSTALLED_BINARIES assignment in $install_script" >&2
  exit 1
}
eval "$assignment"

# Every input must be present before anything is staged — all failures named in one line each.
missing=()
for name in "${INSTALLED_BINARIES[@]}"; do
  [ -f "$release_dir/$name" ] || missing+=("$release_dir/$name")
done
[ -f "$web_dist/index.html" ] || missing+=("$web_dist/index.html")
[ -f "$codex_acp" ] || missing+=("$codex_acp")
if [ ${#missing[@]} -gt 0 ]; then
  for f in "${missing[@]}"; do echo "package-deb: missing input: $f" >&2; done
  exit 1
fi

stage="$(mktemp -d "${out%.deb}.stage.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$(dirname "$out")" \
  "$stage/DEBIAN" \
  "$stage/usr/bin" \
  "$stage/usr/share/tddy/web" \
  "$stage/etc/tddy" \
  "$stage/lib/systemd/system"

for name in "${INSTALLED_BINARIES[@]}"; do
  install -m 0755 "$release_dir/$name" "$stage/usr/bin/$name"
done
install -m 0755 "$codex_acp" "$stage/usr/bin/codex-acp"

cp -a "$web_dist/." "$stage/usr/share/tddy/web/"

# daemon.yaml from template; paths fixed for FHS. Every placeholder the template defines must be
# substituted here — an unsubstituted one would leave the daemon writing to a literal
# "__DAEMON_LOG_DIR__" / "__AUTH_STORAGE_DIR__" directory at runtime.
sed -e "s#__INSTALL_BIN_DIR__#/usr/bin#g" \
    -e "s#__WEB_BUNDLE_PATH__#/usr/share/tddy/web#g" \
    -e "s#__DAEMON_LOG_DIR__#/var/log/tddy-daemon#g" \
    -e "s#__AUTH_STORAGE_DIR__#/var/lib/tddy#g" \
    "$root_dir/daemon.yaml.production" > "$stage/etc/tddy/daemon.yaml"
chmod 0644 "$stage/etc/tddy/daemon.yaml"

cat > "$stage/lib/systemd/system/tddy-daemon.service" <<UNIT
[Unit]
Description=tddy-daemon multi-user daemon
After=network.target

[Service]
Type=simple
ExecStart=/usr/bin/tddy-daemon -c /etc/tddy/daemon.yaml
Restart=on-failure
RestartSec=5
# Above a session stop's worst case — the SIGTERM grace, a capture of an agent still running, and
# the answer's slack (`#hard-stop` 3/5). Explicit (systemd's default would do) so the bound the
# daemon shuts down under is visible here.
TimeoutStopSec=70

[Install]
WantedBy=multi-user.target
UNIT
chmod 0644 "$stage/lib/systemd/system/tddy-daemon.service"

installed_size="$(du -sk --exclude=DEBIAN "$stage" | awk '{print $1}')"
cat > "$stage/DEBIAN/control" <<CTRL
Package: ${pkg_name}
Version: ${version}
Section: utils
Priority: optional
Architecture: ${arch}
Maintainer: ${maintainer}
Depends: ${depends}
Installed-Size: ${installed_size}
Description: tddy — TDD-driven coder daemon, CLI, tools, and web dashboard
 Bundles tddy-daemon, tddy-coder, tddy-tools, tddy-index-daemon, tddy-remote-git-repo, tddy-askpass, tddy-session-sync,
 tddy-sandbox-runner and codex-acp,
 the tddy-web static dashboard at /usr/share/tddy/web,
 a default systemd unit, and /etc/tddy/daemon.yaml.
CTRL

cat > "$stage/DEBIAN/conffiles" <<CONF
/etc/tddy/daemon.yaml
CONF

cat > "$stage/DEBIAN/postinst" <<'POST'
#!/bin/sh
set -e
if [ "$1" = "configure" ]; then
  if command -v systemctl >/dev/null 2>&1; then
    systemctl daemon-reload || true
    systemctl enable tddy-daemon.service || true
    systemctl restart tddy-daemon.service || true
  fi
fi
POST
chmod 0755 "$stage/DEBIAN/postinst"

cat > "$stage/DEBIAN/prerm" <<'PRE'
#!/bin/sh
set -e
if [ "$1" = "remove" ] || [ "$1" = "deconfigure" ]; then
  if command -v systemctl >/dev/null 2>&1; then
    systemctl stop tddy-daemon.service    || true
    systemctl disable tddy-daemon.service || true
  fi
fi
PRE
chmod 0755 "$stage/DEBIAN/prerm"

echo "package-deb: building ${out}"
dpkg-deb --root-owner-group --build "$stage" "$out" >/dev/null
