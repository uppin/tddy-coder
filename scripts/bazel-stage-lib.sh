# Shared by scripts/bazel-bins.sh and scripts/bazel-web-dist.sh (sourced, never run): the one Bazel
# build a staging script makes, the paths it reports, and the copy of the web bundle.
#
# No second Bazel call finds the outputs. `bazel build --show_result=N` ends its output with
#
#     Target //pkg:name up-to-date:
#       /abs/path/to/the/output
#
# for each requested target, the paths absolute under Bazel's execution root — so a cquery and a
# `bazel info execution_root` after the build are not needed (each costs a server round trip and, for
# the cquery, an analysis of the whole target set again).
#
# This parses human-readable text, so it is pinned twice: Bazel's version is fixed by .bazelversion, and
# scripts/bazel-stage-lib.test.ts parses a sample captured from a real build of that version
# (scripts/fixtures/bazel-show-result.txt). `--show_result=N` must be high: the default prints the
# outputs of a single target only. A label with no reported path is never guessed at — built_path
# prints nothing for it and every caller refuses, staging nothing.
#
# Runs on a host with neither nix nor bun, and on the bash 3.2 macOS ships.

# bazel_build_reporting <log> <bazel build args...>
# Runs `bazel build` through scripts/bazel-run.sh (BAZEL must name it), shows its output as it comes
# and keeps a copy in <log> for built_path. Returns Bazel's own exit status.
bazel_build_reporting() {
  local log="$1"
  shift
  local status
  # A pipeline's status is that of its last command; PIPESTATUS keeps Bazel's.
  set +e
  "$BAZEL" build --show_result=1000000 "$@" 2>&1 | tee "$log"
  status="${PIPESTATUS[0]}"
  set -e
  return "$status"
}

# built_path <log> <label> [<file-name>]
# The path Bazel reported for <label> in <log>. A target with several outputs yields the one named
# <file-name> (default: the part of the label after the colon), else the first.
built_path() {
  local log="$1" label="${2#@@}" want="${3:-${2##*:}}"
  awk -v label="$label" -v want="$want" '
    $1 == "Target" && $2 == label { on = 1; next }
    on && /^  [^ ]/ {
      path = substr($0, 3)
      if (first == "") first = path
      n = split(path, parts, "/")
      if (parts[n] == want && match_ == "") match_ = path
      next
    }
    { on = 0 }
    END { if (match_ != "") print match_; else if (first != "") print first }
  ' "$log"
}

# stage_web_bundle <bundle-dir> <out>
# A writable copy of the built bundle at <out>, replacing what is there only once the whole copy
# exists. Returns 1, naming the problem, when the bundle holds no index.html.
stage_web_bundle() {
  local bundle="$1" out="$2" staging
  if [[ ! -f "$bundle/index.html" ]]; then
    echo "bazel-web-dist: the built bundle holds no index.html at $bundle; nothing staged" >&2
    return 1
  fi
  # A copy beside the destination, then a rename over it: the folder is replaced only once the whole
  # copy is there, and a reader of the old folder keeps a whole tree while the copy runs.
  staging="$out.staging.$$"
  rm -rf "$staging"
  mkdir -p "$staging"
  cp -R "$bundle/." "$staging/"
  chmod -R u+w "$staging"
  rm -rf "$out"
  mv "$staging" "$out"
}
