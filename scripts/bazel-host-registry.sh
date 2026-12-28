#!/usr/bin/env bash
# Point Bazel's npm downloads at the npm registry a host's own npm settings name.
#
#   scripts/bazel-host-registry.sh
#
# It reads the last `registry=` line of ~/.npmrc (never a token), writes ~/.config/bazel/downloads.cfg
# with that registry in place of the public one and the public one blocked, and ~/.config/bazel/
# tddy.bazelrc, which names that file as Bazel's --downloader_config. ~/.bazelrc gets one try-import
# line, so a plain `bazel` reads the settings too. The repository's scripts pass --nohome_rc, so
# ~/.bazelrc does not reach them; scripts/bazel-run.sh names the settings itself with --bazelrc= when
# the file exists, and so does tddy-code-restructuring.
#
# Bazel obeys one downloader file only, the last one named. The rewrite and block lines of every
# file the host already names — in ~/.bazelrc, in an earlier ~/.config/bazel/downloads.cfg and in
# the user.bazelrc of the worktree this runs in — move into the one file, with its npm lines
# replaced, never doubled.
#
# A host that names no registry, or the public one, is told so and nothing is written.
set -euo pipefail

say() { echo "bazel-host-registry: $*"; }

CONFIG="$HOME/.config/bazel/downloads.cfg"
SETTINGS="$HOME/.config/bazel/tddy.bazelrc"
BAZELRC="$HOME/.bazelrc"

# --- the registry, and nothing else, of ~/.npmrc ---

registry=""
if [[ -f "$HOME/.npmrc" ]]; then
  while IFS= read -r line || [[ -n "$line" ]]; do
    case "$line" in registry=*) registry="${line#registry=}" ;; esac
  done <"$HOME/.npmrc"
fi
case "$registry" in
  https://registry.npmjs.org/* | http://registry.npmjs.org/* | "")
    say "no private npm registry in $HOME/.npmrc; Bazel keeps the public one nothing is written for"
    exit 1
    ;;
esac
host="${registry#*://}"
host="${host%/}"

# --- the rewrite and block lines of the downloader files the host already has ---

lines=()

# Takes the rewrite and block lines of one downloader config, without its npm lines: they are
# replaced below, never doubled.
take_lines() {
  local file="$1" line
  [[ -f "$file" ]] || return 0
  while IFS= read -r line || [[ -n "$line" ]]; do
    case "$line" in
      rewrite* | block*)
        case "$line" in *registry.npmjs.org*) ;; *) lines+=("$line") ;; esac
        ;;
    esac
  done <"$file"
}

# The downloader files ~/.bazelrc and the worktree's user.bazelrc name. The worktree is where this
# script sits: its scripts/ is one level below the root.
for rc in "$BAZELRC" "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/user.bazelrc"; do
  [[ -f "$rc" ]] || continue
  while IFS= read -r line || [[ -n "$line" ]]; do
    case "$line" in
      *--downloader_config=*) take_lines "${line#*--downloader_config=}" ;;
    esac
  done <"$rc"
done
take_lines "$CONFIG"

# The host's registry in the public one's place, and the public one blocked: an unreachable private
# registry fails the download, and nothing falls back.
lines+=("rewrite registry.npmjs.org/(.*) $host/\$1" "block registry.npmjs.org")

# --- the three files, each only when it changes ---

wanted="$(printf '%s\n' "${lines[@]}" | awk '!seen[$0]++')"
if [[ ! -f "$CONFIG" ]] || [[ "$(cat "$CONFIG")" != "$wanted" ]]; then
  mkdir -p "$(dirname "$CONFIG")"
  printf '%s\n' "$wanted" >"$CONFIG"
fi

line="common --downloader_config=$CONFIG"
if [[ ! -f "$SETTINGS" ]] || ! grep -qxF "$line" "$SETTINGS"; then
  mkdir -p "$(dirname "$SETTINGS")"
  printf '%s\n' "$line" >"$SETTINGS"
fi

import_line="try-import $SETTINGS"
if [[ ! -f "$BAZELRC" ]] || ! grep -qxF "$import_line" "$BAZELRC"; then
  printf '%s\n' "$import_line" >>"$BAZELRC"
fi

say "wrote $CONFIG: npm downloads go to $registry, and registry.npmjs.org is blocked"
say "wrote $SETTINGS"
say "$BAZELRC imports the settings"
