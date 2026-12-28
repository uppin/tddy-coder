#!/usr/bin/env bash
# publish.sh — build and publish a tddy .deb to an apt repository.
#
# Usage:
#   ./publish.sh <repo-path> [--build]
#
# <repo-path> is an rsync-style destination of the apt repo root, e.g.
#   pi@192.168.1.1:apt-repo
#   /mnt/storage/apt-repo
#
# Options:
#   --build   Run ./release and scripts/bazel-web-dist.sh before packaging (the binaries and the web
#             bundle, both from Bazel; neither nix nor bun needed).
#
# Environment overrides:
#   PUBLISH_PKG_NAME    package name      (default: tddy)
#   PUBLISH_VERSION     version           (default: parsed from packages/tddy-coder/Cargo.toml)
#   PUBLISH_ARCH        debian arch       (default: dpkg --print-architecture)
#   PUBLISH_MAINTAINER  Maintainer field  (default: "tddy <ops@indrasius.lt>")
#   PUBLISH_DEPENDS     Depends field     (default: libc6)
#   PUBLISH_INCOMING    subdir under repo (default: incoming)
#   PUBLISH_GPG_KEY_ID  if set, sign .deb with dpkg-sig (must be installed)
#
# The packaging half — staging, control, conffiles, postinst/prerm, dpkg-deb — lives in
# scripts/package-deb.sh, shared with CI's snapshot packaging (#snapshot 3/4); PUBLISH_MAINTAINER
# and PUBLISH_DEPENDS are honoured there.
#
# Layout in the .deb:
#   /usr/bin/{tddy-daemon,tddy-coder,tddy-tools,tddy-index-daemon,tddy-remote-git-repo,
#            tddy-askpass, tddy-session-sync,tddy-sandbox-runner,codex-acp}
#   /usr/share/tddy/web/...
#   /etc/tddy/daemon.yaml          (conffile, from daemon.yaml.production)
#   /lib/systemd/system/tddy-daemon.service

set -euo pipefail
cd "$(dirname "$0")"
ROOT_DIR="$(pwd)"

if [[ $# -lt 1 ]]; then
  echo "Usage: $0 <repo-path> [--build]" >&2
  exit 1
fi

REPO_PATH="$1"; shift
WANT_BUILD=false
for arg in "$@"; do
  case "$arg" in
    --build) WANT_BUILD=true ;;
    *) echo "publish: unknown option: $arg" >&2; exit 1 ;;
  esac
done

PKG_NAME="${PUBLISH_PKG_NAME:-tddy}"
ARCH="${PUBLISH_ARCH:-$(dpkg --print-architecture)}"
INCOMING="${PUBLISH_INCOMING:-incoming}"
VERSION="${PUBLISH_VERSION:-$(grep -m1 '^version' packages/tddy-coder/Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')}"
[[ -n "$VERSION" ]] || { echo "publish: failed to determine version" >&2; exit 1; }

if "$WANT_BUILD"; then
  echo "publish: ./release"
  ./release
  echo "publish: scripts/bazel-web-dist.sh (the bundle the .deb ships)"
  ./scripts/bazel-web-dist.sh --out packages/tddy-web/dist
fi

# codex-acp from bun lock platform package
case "$(uname -s)" in
  Linux)  os=linux ;;
  Darwin) os=darwin ;;
  *) echo "publish: unsupported OS: $(uname -s)" >&2; exit 1 ;;
esac
case "$(uname -m)" in
  x86_64|amd64) cpu=x64 ;;
  aarch64|arm64) cpu=arm64 ;;
  *) echo "publish: unsupported CPU: $(uname -m)" >&2; exit 1 ;;
esac
CODEX_ACP_NATIVE="${ROOT_DIR}/node_modules/@zed-industries/codex-acp-${os}-${cpu}/bin/codex-acp"
[[ -f "$CODEX_ACP_NATIVE" ]] || {
  echo "publish: missing codex-acp native binary: $CODEX_ACP_NATIVE" >&2
  echo "publish: run './dev bun install' from repo root" >&2
  exit 1
}

# Note: when packaging on a host that differs from the target, set PUBLISH_ARCH explicitly.
echo "publish: pkg=${PKG_NAME} version=${VERSION} arch=${ARCH}"

# The packaging half (staging, control, conffiles, postinst/prerm, dpkg-deb build) is
# scripts/package-deb.sh, shared with CI's snapshot packaging. It fails naming every missing
# input — run ./release or pass --build when a release binary is what is missing.
DEB_DIR="${ROOT_DIR}/target/deb"
DEB_FILE="${DEB_DIR}/${PKG_NAME}_${VERSION}_${ARCH}.deb"
mkdir -p "$DEB_DIR"
bash scripts/package-deb.sh \
  --release-dir "${ROOT_DIR}/target/release" \
  --web-dist "${ROOT_DIR}/packages/tddy-web/dist" \
  --codex-acp "$CODEX_ACP_NATIVE" \
  --version "$VERSION" \
  --arch "$ARCH" \
  --out "$DEB_FILE"

# Optional per-package signing
if [[ -n "${PUBLISH_GPG_KEY_ID:-}" ]]; then
  if command -v dpkg-sig >/dev/null 2>&1; then
    echo "publish: signing ${DEB_FILE##*/} with key ${PUBLISH_GPG_KEY_ID}"
    dpkg-sig --sign builder -k "$PUBLISH_GPG_KEY_ID" "$DEB_FILE"
  else
    echo "publish: PUBLISH_GPG_KEY_ID set but dpkg-sig not installed; skipping per-package signing" >&2
  fi
fi

# Upload
DEST="${REPO_PATH%/}/${INCOMING}/"
echo "publish: uploading ${DEB_FILE##*/} -> ${DEST}"
case "$REPO_PATH" in
  *:*)
    SSH_HOST="${REPO_PATH%%:*}"
    REMOTE_DIR="${REPO_PATH#*:}"
    ssh "$SSH_HOST" "mkdir -p '${REMOTE_DIR}/${INCOMING}'"
    rsync -avh --chmod=F644,D755 "$DEB_FILE" "$DEST"
    ;;
  *)
    mkdir -p "${REPO_PATH%/}/${INCOMING}"
    rsync -avh --chmod=F644,D755 "$DEB_FILE" "$DEST"
    ;;
esac

echo "publish: done. Refresh repo metadata on the server, e.g.:"
case "$REPO_PATH" in
  *:*) echo "  ssh ${REPO_PATH%%:*} 'cd ${REPO_PATH#*:} && reprepro processincoming default'" ;;
  *)   echo "  (cd $REPO_PATH && reprepro processincoming default)" ;;
esac
