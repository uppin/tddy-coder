#!/usr/bin/env bash
# Build binaries of this repository with Bazel and stage them under their Cargo names.
#
#   scripts/bazel-bins.sh --profile debug|release (--set <set> | --bin <name> | --label <name>=<label>)... [--web-dist <dir>] --out <dir>
#
#   scripts/bazel-bins.sh --profile release --set release --out target/release
#   scripts/bazel-bins.sh --profile release --set release --set desktop --web-dist packages/tddy-web/dist --out target/release
#   scripts/bazel-bins.sh --profile debug --bin tddy-coder --bin examples/echo_server --out target/debug
#   scripts/bazel-bins.sh --profile debug --set dev --label tddy-desktop=//packages/tddy-desktop/src-tauri:bin-tddy-desktop --out target/debug
#
# Names, labels and sets come from bazel/binaries.tsv; --label builds a target the table does not
# list and stages it under the name before the `=` (a launcher that stages one binary of its own
# next to the set it builds, naming the label it starts).
#
# ONE Bazel invocation builds everything asked for (`-c opt` for release): the rows of every --set,
# --bin and --label, and — with `--web-dist <dir>` — //packages/tddy-web:dist, whose output directory is
# then staged at <dir> by scripts/bazel-stage-lib.sh (a writable copy, replacing <dir> only once whole).
# The output paths come out of that same build (`--show_result`, see the library): there is no cquery and
# no `bazel info` afterwards. Every file is COPIED to <dir>/<name>, writable and executable: the daemon
# finds its siblings beside its own executable, and on Linux `current_exe()` resolves a symlink into
# Bazel's output tree, where there are none.
#
# Runs on a host with neither nix nor bun, and on the bash 3.2 macOS ships.
#
# Exit status: 0 staged; 1 a build failed or a binary is missing; 2 a wrong argument (Bazel not run).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TABLE="$ROOT/bazel/binaries.tsv"
BAZEL="$ROOT/scripts/bazel-run.sh"
WEB_TARGET="//packages/tddy-web:dist"
# shellcheck source=./bazel-stage-lib.sh
source "$ROOT/scripts/bazel-stage-lib.sh"

refuse() {
  echo "bazel-bins: $1" >&2
  echo "usage: scripts/bazel-bins.sh --profile debug|release (--set <set> | --bin <name>)... --out <dir>" >&2
  exit 2
}

profile=""
out=""
wanted_sets=()
wanted_bins=()
wanted_labels=()
web_dist=""
while [[ $# -gt 0 ]]; do
  [[ $# -ge 2 ]] || refuse "$1 needs a value"
  case "$1" in
    --profile) profile="$2" ;;
    --set) wanted_sets+=("$2") ;;
    --bin) wanted_bins+=("$2") ;;
    --label)
      [[ "$2" == *=* ]] || refuse "--label takes <staged-name>=<label>, not '$2'"
      wanted_labels+=("$2")
      ;;
    --out) out="$2" ;;
    --web-dist)
      web_dist="$2"
      case "$web_dist" in
        /*) ;;
        *) web_dist="$PWD/$web_dist" ;;
      esac
      ;;
    *) refuse "unknown argument: $1" ;;
  esac
  shift 2
done

flags=()
case "$profile" in
  debug) ;;
  release) flags=(-c opt) ;;
  *) refuse "--profile must be debug or release, not '$profile'" ;;
esac
[[ -n "$out" ]] || refuse "--out is required"
[[ ${#wanted_sets[@]} -gt 0 || ${#wanted_bins[@]} -gt 0 || ${#wanted_labels[@]} -gt 0 ]] ||
  refuse "name at least one --set, --bin or --label"

# The table, row by row.
names=()
labels=()
member_of=()
while IFS=$'\t' read -r name label in_sets; do
  [[ -z "$name" || "$name" == \#* ]] && continue
  names+=("$name")
  labels+=("$label")
  member_of+=(",$in_sets,")
done <"$TABLE"

# The rows asked for, each once, in the order of the request.
chosen=()
choose() {
  local row
  for row in ${chosen[@]+"${chosen[@]}"}; do
    [[ "$row" -eq "$1" ]] && return 0
  done
  chosen+=("$1")
}
for set_name in ${wanted_sets[@]+"${wanted_sets[@]}"}; do
  found=false
  for row in "${!names[@]}"; do
    if [[ "${member_of[$row]}" == *",$set_name,"* ]]; then
      choose "$row"
      found=true
    fi
  done
  [[ "$found" == true ]] || refuse "no set '$set_name' in bazel/binaries.tsv"
done
for bin_name in ${wanted_bins[@]+"${wanted_bins[@]}"}; do
  found=false
  for row in "${!names[@]}"; do
    if [[ "${names[$row]}" == "$bin_name" ]]; then
      choose "$row"
      found=true
    fi
  done
  [[ "$found" == true ]] || refuse "no binary '$bin_name' in bazel/binaries.tsv"
done
for label_spec in ${wanted_labels[@]+"${wanted_labels[@]}"}; do
  # The label is not in the table: it joins the rows as its own, staged under the name before `=`.
  names+=("${label_spec%%=*}")
  labels+=("${label_spec#*=}")
  member_of+=(",")
  choose "$(( ${#names[@]} - 1 ))"
done

targets=()
for row in "${chosen[@]}"; do
  targets+=("${labels[$row]}")
done
# The web bundle rides in the same build: one more label asked for, its output directory staged at
# --web-dist once the build is known to have produced everything.
if [[ -n "$web_dist" ]]; then
  targets+=("$WEB_TARGET")
fi

log="$(mktemp "${TMPDIR:-/tmp}/bazel-bins.XXXXXX")"
trap 'rm -f "$log"' EXIT
bazel_build_reporting "$log" ${flags[@]+"${flags[@]}"} "${targets[@]}" || {
  echo "bazel-bins: the build failed; nothing staged" >&2
  exit 1
}

# Every file is found before the first is copied, so a missing one leaves <dir> as it was.
files=()
for row in "${chosen[@]}"; do
  path="$(built_path "$log" "${labels[$row]}")"
  if [[ -z "$path" || ! -f "$path" ]]; then
    echo "bazel-bins: ${names[$row]} (${labels[$row]}) was not built: ${path:-bazel reports no file}" >&2
    exit 1
  fi
  files+=("$path")
done
if [[ -n "$web_dist" ]]; then
  bundle="$(built_path "$log" "$WEB_TARGET")"
  if [[ -z "$bundle" || ! -f "$bundle/index.html" ]]; then
    echo "bazel-bins: the web bundle ($WEB_TARGET) was not built: ${bundle:-bazel reports no file}; nothing staged" >&2
    exit 1
  fi
fi

# A copy beside the destination, then a rename over it: a binary that is running keeps its old file.
# One that has not changed is left alone, as cargo leaves it, because replacing the file under a running
# process turns its own executable path into a deleted one, which it can no longer start again. The copy
# is named after this run, so two runs staging at once do not write into each other's.
for index in "${!chosen[@]}"; do
  destination="$out/${names[${chosen[$index]}]}"
  mkdir -p "$(dirname "$destination")"
  if [[ ! -L "$destination" && -x "$destination" && -w "$destination" ]] &&
    cmp -s "${files[$index]}" "$destination"; then
    continue
  fi
  cp -L "${files[$index]}" "$destination.staging.$$"
  chmod 755 "$destination.staging.$$"
  mv -f "$destination.staging.$$" "$destination"
done

if [[ -n "$web_dist" ]]; then
  stage_web_bundle "$bundle" "$web_dist"
fi
