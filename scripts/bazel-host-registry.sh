#!/usr/bin/env bash
# Make Bazel download npm packages from this host's private npm registry.
#
#   scripts/bazel-host-registry.sh
#
# For a host that cannot reach registry.npmjs.org, which the repository names. The registry is the
# `registry=` line of ~/.npmrc; no token is read. The script writes
#
#   ~/.config/bazel/downloads.cfg   sends registry.npmjs.org to that registry, and blocks it: when the
#                                   private registry does not answer, the download fails
#   ~/.config/bazel/tddy.bazelrc    names that file to Bazel
#   ~/.bazelrc                      gets one line that imports it, for a plain `bazel`
#
# The repository's own scripts run Bazel with --nohome_rc, so scripts/bazel-run.sh and
# tddy-code-restructuring name tddy.bazelrc themselves.
#
# Bazel obeys one downloader file, the last one named. So the lines of the files this host already
# names, in ~/.bazelrc and in the checkout's user.bazelrc, are taken over (a crates proxy, say).
# Running it again changes nothing.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DOWNLOADS="$HOME/.config/bazel/downloads.cfg"
SETTINGS="$HOME/.config/bazel/tddy.bazelrc"
BAZELRC="$HOME/.bazelrc"

registry=""
if [[ -f "$HOME/.npmrc" ]]; then
  registry="$(sed -n 's/^[[:space:]]*registry[[:space:]]*=[[:space:]]*//p' "$HOME/.npmrc" | tail -n 1)"
fi
host="${registry#*://}"
host="${host%/}"
if [[ -z "$host" || "$host" = registry.npmjs.org ]]; then
  echo "bazel-host-registry: no private npm registry in $HOME/.npmrc, so nothing was written" >&2
  exit 1
fi

# The downloader files that are in use, each once.
named_files() {
  local rc
  for rc in "$BAZELRC" "$ROOT/user.bazelrc"; do
    [[ ! -f "$rc" ]] || sed -n 's/^[^#]*--downloader_config=\([^[:space:]]*\).*/\1/p' "$rc"
  done
  echo "$DOWNLOADS"
}

wanted="$(
  while IFS= read -r file; do
    [[ ! -f "$file" ]] || grep -v -e '^[[:space:]]*#' -e '^[[:space:]]*$' -e 'registry\.npmjs\.org' "$file" || true
  done < <(named_files) | awk '!seen[$0]++'
  echo "rewrite registry.npmjs.org/(.*) $host/\$1"
  echo "block registry.npmjs.org"
)"

mkdir -p "$(dirname "$DOWNLOADS")"
printf '%s\n' "$wanted" >"$DOWNLOADS"
echo "common --downloader_config=$DOWNLOADS" >"$SETTINGS"

import="try-import $SETTINGS"
if ! grep -qxF "$import" "$BAZELRC" 2>/dev/null; then
  # A last line without its newline must not swallow this one.
  [[ ! -s "$BAZELRC" || -z "$(tail -c 1 "$BAZELRC")" ]] || echo >>"$BAZELRC"
  echo "$import" >>"$BAZELRC"
fi

echo "bazel-host-registry: npm packages now come from $host, and never from registry.npmjs.org"
echo "bazel-host-registry: wrote $DOWNLOADS and $SETTINGS, which $BAZELRC imports"
