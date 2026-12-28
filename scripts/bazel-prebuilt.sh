# Build Bazel targets that must already be built, and refuse when Bazel had to do the work itself.
# Sourced by scripts/bazel-e2e.sh and scripts/bazel-web-rust.sh, which set BAZEL (scripts/bazel-run.sh).
#
#   bazel_prebuilt '<mnemonics that may run>' <bazel build argument>...
#
# What Bazel ran is read from its execution log: one entry per program it ran or took from a cache,
# each with the mnemonic of its action. An entry that is not a cache hit, of a mnemonic outside the
# given list, is work Bazel did itself. What Bazel does without a program (writing a file, a symlink)
# and what it had built already are not in the log. Bazel leaves it unsorted: to sort it, Bazel holds
# all of it in memory once the build is done, and a CI runner has run out of memory on that.
#
# Returns 1, naming the mnemonics and how often each ran, when the build fails, when Bazel wrote no
# log, or when it did such work itself. The message is on stderr.

bazel_prebuilt() {
  local may_run="$1" dir log ran status=0
  shift
  dir="$(mktemp -d "${TMPDIR:-/tmp}/bazel-prebuilt.XXXXXX")" || return 1
  log="$dir/execution-log.json"
  if ! "$BAZEL" build --execution_log_json_file="$log" --noexecution_log_sort "$@"; then
    echo "bazel-prebuilt: the build failed" >&2
    status=1
  elif [[ ! -f "$log" ]]; then
    echo "bazel-prebuilt: Bazel wrote no execution log, so what it ran is not known" >&2
    status=1
  else
    # The entries are pretty-printed objects, one after another: a line that starts with `}` ends one.
    ran="$(awk -v may=" $may_run " '
      /^  "mnemonic": / { split($0, field, "\""); mnemonic = field[4] }
      /^  "cacheHit": true/ { hit = 1 }
      /^}/ {
        if (!hit && index(may, " " mnemonic " ") == 0) count[mnemonic]++
        mnemonic = ""; hit = 0
      }
      END { for (name in count) print count[name] " " name }
    ' "$log" | sort -k2 | paste -sd, -)" || status=1
    if [[ -n "$ran" ]]; then
      echo "bazel-prebuilt: Bazel did work itself: $ran" >&2
      status=1
    fi
  fi
  rm -rf "$dir"
  return "$status"
}
