#!/usr/bin/env bash
# scripts/bazel-acceptance.sh — check a #bazel-rust acceptance list with Bazel, outside nix.
#
# Usage:
#   scripts/bazel-acceptance.sh [--capabilities <tag,...>] bazel/acceptance/<node>.txt [more lists...]
#   scripts/bazel-acceptance.sh [--capabilities <tag,...>] --all   # every list under bazel/acceptance/
#
# `--capabilities` names what this host offers (`scripts/bazel-capabilities.sh`): the `nonhermetic-test`
# targets of each named tag run after the hermetic ones, each tag in a `bazel test --config=<tag>` of
# its own; a tag not named is built and not run. A host tool a named tag needs that is missing fails the
# run before Bazel starts.
#
# Naming a tag says the host offers it, so each of its tests has to run there. libtest counts a test that
# prints `SKIP: <why>` (or `Skipping:`) and returns as passed, so the logs of a named tag's targets are
# read: such a line fails the run, naming the target, the test and the reason, and so does a target that
# passed without leaving a log. The `seatbelt` tests macOS runs without being named are not held to this.
#
# A list holds one directive per line (blank lines and `#` comments are ignored):
#   build    <label>                 the target must build
#   test     <label>                 the target must build and its test must pass
#   qemu-test <label>                a non-hermetic qemu target: it must build here, and it is run
#                                    exactly like a `nonhermetic-test qemu <label>` line — only when
#                                    `--capabilities` names `qemu`, with the QEMU of //bazel:qemu
#                                    first on the tests' PATH on Linux (the host's on macOS);
#                                    without it, built and not run
#   nonhermetic-test <tag> <label>   a non-hermetic target requiring host capability `<tag>` (e.g.
#                                    `host-root`, `cgroups`): it must build here, and it is run only
#                                    when `--capabilities` names `<tag>`. `seatbelt` (the target applies
#                                    its own seatbelt profile, which macOS refuses inside Bazel's sandbox,
#                                    and needs nothing from nix) is also run on macOS without being named
#   macos-build <label>              `build` on macOS; elsewhere named and NOT built: the target is
#   macos-test <label>               `test` on macOS; incompatible with the host's platform
#   excluded <test file> <todo file> a test left out of Bazel; the TODO must exist and name the file
#
# Bazel runs through `scripts/bazel-run.sh`: `env -i` with a PATH that holds no nix directory, so a pass
# proves the build needs no nix shell. A `bazel` that resolves under /nix is refused. Exit 0 only when
# every list passes.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CLEAN_PATH="/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"

die() {
  echo "bazel-acceptance: $*" >&2
  exit 1
}

# This builds Rust, and is refused like every other build in a snapshot-mode worktree. It does not go
# through scripts/bazel-run.sh, so it asks for itself.
# shellcheck source=../snapshot-mode
source "$ROOT/snapshot-mode"
if snapshot_sha="$(snapshot_mode_read_sha "$ROOT")"; then
  snapshot_mode_guard_error "$snapshot_sha"
  exit 1
fi

usage() {
  sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//' >&2
  exit 2
}

capabilities=()
if [[ $# -gt 0 && "$1" == "--capabilities" ]]; then
  [[ $# -ge 2 && -n "$2" ]] || usage
  IFS=, read -r -a capabilities <<<"$2"
  shift 2
  # The tools are looked for on the PATH the tests get (CLEAN_PATH, through bazel-run.sh), not the caller's.
  PATH="$CLEAN_PATH" "$ROOT/scripts/bazel-capabilities.sh" require "${capabilities[@]}" ||
    die "this host does not offer the capabilities ${capabilities[*]}"
fi

[[ $# -gt 0 ]] || usage

lists=()
if [[ "$1" == "--all" ]]; then
  [[ $# -eq 1 ]] || usage
  shopt -s nullglob
  lists=("$ROOT"/bazel/acceptance/*.txt)
  shopt -u nullglob
  [[ ${#lists[@]} -gt 0 ]] || die "no acceptance list under bazel/acceptance/"
else
  for list in "$@"; do
    [[ "$list" == /* ]] || list="$PWD/$list"
    lists+=("$list")
  done
fi

build_labels=()
test_labels=()
nonhermetic_entries=()
macos_only_labels=()
on_macos=false
[[ "$(uname -s)" == Darwin ]] && on_macos=true
problems=0

for list in "${lists[@]}"; do
  [[ -f "$list" ]] || die "no such acceptance list: $list"
  line_no=0
  while IFS= read -r line || [[ -n "$line" ]]; do
    line_no=$((line_no + 1))
    line="${line%%#*}"
    read -r -a words <<<"$line" || true
    [[ ${#words[@]} -gt 0 ]] || continue
    where="${list#"$ROOT"/}:$line_no"
    case "${words[0]}" in
      build)
        [[ ${#words[@]} -eq 2 ]] || die "$where: expected 'build <label>'"
        build_labels+=("${words[1]}")
        ;;
      test)
        [[ ${#words[@]} -eq 2 ]] || die "$where: expected 'test <label>'"
        test_labels+=("${words[1]}")
        ;;
      qemu-test)
        [[ ${#words[@]} -eq 2 ]] || die "$where: expected 'qemu-test <label>'"
        # A `qemu` capability runs them like any other named tag's, so they are a non-hermetic entry of it.
        nonhermetic_entries+=("qemu ${words[1]}")
        build_labels+=("${words[1]}")
        ;;
      nonhermetic-test)
        [[ ${#words[@]} -eq 3 ]] || die "$where: expected 'nonhermetic-test <tag> <label>'"
        nonhermetic_entries+=("${words[1]} ${words[2]}")
        build_labels+=("${words[2]}")
        ;;
      macos-build | macos-test)
        [[ ${#words[@]} -eq 2 ]] || die "$where: expected '${words[0]} <label>'"
        if ! $on_macos; then
          macos_only_labels+=("${words[1]}")
        elif [[ "${words[0]}" == macos-build ]]; then
          build_labels+=("${words[1]}")
        else
          test_labels+=("${words[1]}")
        fi
        ;;
      excluded)
        [[ ${#words[@]} -eq 3 ]] || die "$where: expected 'excluded <test file> <todo file>'"
        test_file="${words[1]}"
        todo="${words[2]}"
        if [[ ! -e "$ROOT/$test_file" ]]; then
          echo "✗ $where: excluded test $test_file does not exist" >&2
          problems=$((problems + 1))
        elif [[ ! -f "$ROOT/$todo" ]]; then
          echo "✗ $where: $test_file is excluded but its TODO $todo does not exist" >&2
          problems=$((problems + 1))
        elif ! grep -qF "$test_file" "$ROOT/$todo"; then
          echo "✗ $where: $todo does not name the excluded test $test_file" >&2
          problems=$((problems + 1))
        fi
        ;;
      *)
        die "$where: unknown directive '${words[0]}' (expected build, test, qemu-test, nonhermetic-test, macos-build, macos-test or excluded)"
        ;;
    esac
  done <"$list"
done

[[ $problems -eq 0 ]] || die "$problems excluded test(s) without a matching TODO"
if [[ ${#macos_only_labels[@]} -gt 0 ]]; then
  echo "bazel-acceptance: ${#macos_only_labels[@]} macOS-only label(s) are NOT built on $(uname -s) (incompatible with this platform): ${macos_only_labels[*]}"
fi
[[ $((${#build_labels[@]} + ${#test_labels[@]})) -gt 0 ]] || die "the list(s) name no label this host builds"

bazel_bin="${TDDY_BAZEL:-$(PATH="$CLEAN_PATH" command -v bazel || PATH="$CLEAN_PATH" command -v bazelisk || true)}"
[[ -n "$bazel_bin" ]] || die "neither bazel nor bazelisk is on $CLEAN_PATH (see docs/dev/guides/bazel.md)"
case "$(cd "$(dirname "$bazel_bin")" && pwd -P)/$(basename "$bazel_bin")" in
  /nix/*) die "$bazel_bin resolves under /nix; the Bazel build must not depend on nix" ;;
esac

run_bazel() { TDDY_BAZEL="$bazel_bin" "$ROOT/scripts/bazel-run.sh" "$@"; }

mapfile_unique() { printf '%s\n' "$@" | awk 'NF && !seen[$0]++'; }

all_labels=()
while IFS= read -r label; do all_labels+=("$label"); done < <(mapfile_unique "${build_labels[@]+"${build_labels[@]}"}" "${test_labels[@]+"${test_labels[@]}"}")
unique_tests=()
while IFS= read -r label; do unique_tests+=("$label"); done < <(mapfile_unique "${test_labels[@]+"${test_labels[@]}"}")

echo "bazel-acceptance: ${#lists[@]} list(s), ${#all_labels[@]} label(s) to build, ${#unique_tests[@]} test(s) to run, with $bazel_bin"
# The tags whose tests run here: the ones the caller names, in that order, and `seatbelt` on macOS.
run_tags=(${capabilities[@]+"${capabilities[@]}"})
$on_macos && run_tags+=(seatbelt)

# Whether the caller named this tag, rather than the host's platform adding it.
named() { printf '%s\n' "${capabilities[@]+"${capabilities[@]}"}" | grep -qxF -- "$1"; }

# `skips_nothing <bazel test status> <marker> <label>...`: non-zero when a log these targets wrote after
# <marker> holds a skip, or when the call passed and one of them wrote none. A log older than the marker
# is an earlier run's: Bazel keeps it for a target it did not test this time.
skips_nothing() {
  local status="$1" marker="$2" testlogs label target dir log ran bad=0
  shift 2
  testlogs="$(run_bazel info bazel-testlogs)" || return 1
  for label in "$@"; do
    target="${label#//}"
    dir="$testlogs/${target%%:*}/${target##*[:/]}"
    ran=false
    while IFS= read -r log; do
      [[ "$marker" -nt "$log" ]] && continue
      ran=true
      # A passing test's output is under `---- <test> stdout ----` (`--show-output`).
      awk -v label="$label" '
        /^---- .* stdout ----$/ { test = $2 }
        tolower($0) ~ /^skip(ping)?:/ {
          printf "bazel-acceptance: ✗ %s: %s: %s\n", label, (test == "" ? "(no test named)" : test), $0
          found = 1
        }
        END { exit found }
      ' "$log" >&2 || bad=1
    done < <(find "$dir" -name test.log 2>/dev/null)
    if ! $ran && [[ $status -eq 0 ]]; then
      echo "bazel-acceptance: ✗ $label: no test log from this run under $dir, so nothing says its tests ran" >&2
      bad=1
    fi
  done
  return "$bad"
}

# The labels of one tag, each once.
labels_of_tag() {
  printf '%s\n' "${nonhermetic_entries[@]+"${nonhermetic_entries[@]}"}" | awk -v t="$1" '$1 == t && !seen[$2]++ {print $2}'
}

if [[ ${#nonhermetic_entries[@]} -gt 0 ]]; then
  while IFS= read -r tag; do
    tag_labels=()
    while IFS= read -r label; do tag_labels+=("$label"); done < <(labels_of_tag "$tag")
    if printf '%s\n' "${run_tags[@]+"${run_tags[@]}"}" | grep -qxF -- "$tag"; then
      echo "bazel-acceptance: ${#tag_labels[@]} non-hermetic ${tag} test(s) run after the hermetic ones (--config=${tag})"
    else
      echo "bazel-acceptance: ${#tag_labels[@]} non-hermetic ${tag} test(s) are built here but NOT run — name the capability (--capabilities ${tag}) or run them with bazel test --config=${tag} ${tag_labels[*]}"
    fi
  done < <(printf '%s\n' "${nonhermetic_entries[@]}" | awk 'NF && !seen[$1]++ {print $1}')
fi

build_rc=0
run_bazel build --keep_going -- "${all_labels[@]}" || build_rc=$?
test_rc=0
if [[ ${#unique_tests[@]} -gt 0 ]]; then
  # A missing target fails the build above without failing the ones that exist: still run them.
  run_bazel test --keep_going -- "${unique_tests[@]}" || test_rc=$?
fi
while IFS= read -r tag; do
  tag_labels=()
  while IFS= read -r label; do tag_labels+=("$label"); done < <(labels_of_tag "$tag")
  [[ ${#tag_labels[@]} -gt 0 ]] || continue
  if ! named "$tag"; then
    run_bazel test --config="$tag" --keep_going -- "${tag_labels[@]}" || test_rc=$?
    continue
  fi
  marker="$(mktemp "${TMPDIR:-/tmp}/bazel-acceptance.XXXXXX")"
  tag_rc=0
  extra=()
  if [[ "$tag" == qemu ]]; then
    # The tests start Bazel's QEMU (scripts/bazel-qemu.sh), first on the PATH they get; the rest is
    # the clean PATH bazel-run.sh gives, which holds the xorriso and ssh they still take from the
    # host. On macOS the module has no QEMU and the config forwards this PATH, which the capability
    # check held the host's qemu-img on.
    qemu_bin_dir="$("$ROOT/scripts/bazel-qemu.sh")" || die "building //bazel:qemu for the qemu tests failed; see the output above"
    [[ -z "$qemu_bin_dir" ]] || extra+=("--test_env=PATH=$qemu_bin_dir:$CLEAN_PATH")
  fi
  run_bazel test --config="$tag" --test_arg=--show-output --keep_going ${extra[@]+"${extra[@]}"} -- "${tag_labels[@]}" || tag_rc=$?
  skips_nothing "$tag_rc" "$marker" "${tag_labels[@]}" || test_rc=1
  [[ $tag_rc -eq 0 ]] || test_rc=$tag_rc
  rm -f "$marker"
done < <(printf '%s\n' "${run_tags[@]+"${run_tags[@]}"}" | awk 'NF && !seen[$0]++')

if [[ $build_rc -ne 0 || $test_rc -ne 0 ]]; then
  echo "bazel-acceptance: ✗ ${#lists[@]} list(s) checked (build rc=$build_rc, test rc=$test_rc)" >&2
  exit 1
fi
echo "bazel-acceptance: ✓ ${#lists[@]} list(s) pass"
