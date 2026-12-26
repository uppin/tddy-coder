#!/usr/bin/env bash
# The Bazel package of each Cargo package named: `tddy-coder-cli` → `//packages/tddy-coder-cli`.
#
#   scripts/bazel-package.sh <cargo package>...
#   scripts/bazel-package.sh --all              # every workspace member's
#
# Reads the `[package] name` of the workspace's manifests; runs neither cargo nor Bazel. One line per
# name, in order. Exit 2, naming it, for a package no manifest declares.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if [[ $# -eq 0 ]]; then
  echo "usage: scripts/bazel-package.sh (--all | <cargo package>...)" >&2
  exit 2
fi

# The directories of the root manifest's `members` list. Comments go first: a `]` in one does not end
# the list.
members=()
while IFS= read -r member; do
  members+=("$ROOT/$member/Cargo.toml")
done < <(sed 's/#.*//' "$ROOT/Cargo.toml" |
  sed -n '/^members[[:space:]]*=[[:space:]]*\[/,/]/p' | grep -o '"[^"]*"' | tr -d '"')

# `<package name><TAB><directory>` of every member, in the order of the list.
table="$(awk -v root="$ROOT/" '
  FNR == 1 { in_package = 0; found = 0 }
  /^\[/ { in_package = /^\[package\]/ }
  in_package && !found && /^name[[:space:]]*=/ {
    split($0, quoted, "\"")
    directory = substr(FILENAME, length(root) + 1)
    sub(/\/Cargo\.toml$/, "", directory)
    print quoted[2] "\t" directory
    found = 1
  }
' "${members[@]}")"

if [[ "$1" == "--all" ]]; then
  while IFS=$'\t' read -r name directory; do
    echo "//$directory"
  done <<<"$table"
  exit 0
fi

# Every name is resolved before the first is printed: a caller never acts on half a list.
labels=()
for wanted in "$@"; do
  label=""
  while IFS=$'\t' read -r name directory; do
    [[ "$name" == "$wanted" ]] && label="//$directory"
  done <<<"$table"
  if [[ -z "$label" ]]; then
    echo "bazel-package: no workspace member is a package named '$wanted'" >&2
    exit 2
  fi
  labels+=("$label")
done
printf '%s\n' "${labels[@]}"
