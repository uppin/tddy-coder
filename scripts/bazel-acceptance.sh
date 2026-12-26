#!/usr/bin/env bash
# scripts/bazel-acceptance.sh — check a #bazel-rust acceptance list with Bazel, outside nix.
#
# Usage:
#   scripts/bazel-acceptance.sh bazel/acceptance/<node>.txt [more lists...]
#   scripts/bazel-acceptance.sh --all        # every list under bazel/acceptance/
#
# A list holds one directive per line (blank lines and `#` comments are ignored):
#   build    <label>                 the target must build
#   test     <label>                 the target must build and its test must pass
#   qemu-test <label>                a non-hermetic qemu target: it must build here, and it is NOT
#                                    run in this hermetic check (its qemu comes from the nix dev
#                                    shell); run it with `./dev bazel test --config=qemu <label>`
#   nonhermetic-test <tag> <label>   a non-hermetic target requiring host capability `<tag>` (e.g.
#                                    `host-root`, `cgroups`): it must build here, and it is NOT run
#                                    in this hermetic check; run it with `bazel test --config=<tag> <label>`.
#                                    One tag is run here on macOS: `seatbelt` (the target applies its own
#                                    seatbelt profile, which macOS refuses inside Bazel's sandbox, and
#                                    needs nothing from nix) runs in a separate `bazel test --config=seatbelt`
#                                    after the hermetic run; elsewhere it is built, not run
#   macos-build <label>              `build` on macOS; elsewhere named and NOT built: the target is
#   macos-test <label>               `test` on macOS; incompatible with the host's platform
#                                    (`tddy-desktop` on Linux: no WebKitGTK for the sysroot)
#   excluded <test file> <todo file> a test left out of Bazel; the TODO must exist and name the file
#
# Bazel runs under `env -i` with a PATH that holds no nix directory, so a pass proves the build needs
# no nix shell. A `bazel` that resolves under /nix is refused. Exit 0 only when every list passes.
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
  sed -n '2,25p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2
  exit 2
}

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
qemu_labels=()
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
        qemu_labels+=("${words[1]}")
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

bazel_bin="$(PATH="$CLEAN_PATH" command -v bazel || PATH="$CLEAN_PATH" command -v bazelisk || true)"
[[ -n "$bazel_bin" ]] || die "neither bazel nor bazelisk is on $CLEAN_PATH (see docs/dev/guides/bazel.md)"
case "$(cd "$(dirname "$bazel_bin")" && pwd -P)/$(basename "$bazel_bin")" in
  /nix/*) die "$bazel_bin resolves under /nix; the Bazel build must not depend on nix" ;;
esac

# The Bazel version is the committed .bazelversion, passed explicitly: a bazelisk older than 1.20 only
# finds .bazelversion beside a WORKSPACE file, never beside MODULE.bazel, and would run the newest Bazel.
bazel_version="$(tr -d '[:space:]' <"$ROOT/.bazelversion")"
[[ -n "$bazel_version" ]] || die ".bazelversion is empty"

# Bazel outside nix: an empty environment apart from what a login shell would carry. CC is not set,
# so Bazel's C toolchain detection finds the host compiler, never a nix one from a direnv shell.
# --nohome_rc: the check is the repository's .bazelrc alone. A ~/.bazelrc is read after it and wins, so
# a host-wide `build --repository_cache=…` or `startup --macos_qos_class=utility` would change the run.
run_bazel() {
  (cd "$ROOT" && env -i \
    HOME="$HOME" \
    USER="${USER:-$(id -un)}" \
    LOGNAME="${LOGNAME:-$(id -un)}" \
    TMPDIR="${TMPDIR:-/tmp}" \
    TERM="${TERM:-dumb}" \
    PATH="$CLEAN_PATH" \
    USE_BAZEL_VERSION="$bazel_version" \
    "$bazel_bin" --nohome_rc "$@")
}

mapfile_unique() { printf '%s\n' "$@" | awk 'NF && !seen[$0]++'; }

all_labels=()
while IFS= read -r label; do all_labels+=("$label"); done < <(mapfile_unique "${build_labels[@]+"${build_labels[@]}"}" "${test_labels[@]+"${test_labels[@]}"}")
unique_tests=()
while IFS= read -r label; do unique_tests+=("$label"); done < <(mapfile_unique "${test_labels[@]+"${test_labels[@]}"}")

echo "bazel-acceptance: ${#lists[@]} list(s), ${#all_labels[@]} label(s) to build, ${#unique_tests[@]} test(s) to run, with $bazel_bin"
if [[ ${#qemu_labels[@]} -gt 0 ]]; then
  echo "bazel-acceptance: ${#qemu_labels[@]} non-hermetic qemu test(s) are built here but NOT run: their qemu comes from the nix dev shell — run them with ./dev bazel test --config=qemu ${qemu_labels[*]}"
fi
seatbelt_run_labels=()
if [[ ${#nonhermetic_entries[@]} -gt 0 ]]; then
  nonhermetic_tags=()
  while IFS= read -r tag; do nonhermetic_tags+=("$tag"); done < <(printf '%s\n' "${nonhermetic_entries[@]}" | awk '{print $1}' | awk 'NF && !seen[$0]++')
  for tag in "${nonhermetic_tags[@]}"; do
    tag_labels=()
    while IFS= read -r label; do tag_labels+=("$label"); done < <(printf '%s\n' "${nonhermetic_entries[@]}" | awk -v t="$tag" '$1 == t {print $2}' | awk 'NF && !seen[$0]++')
    if [[ "$tag" == seatbelt && "$(uname -s)" == Darwin ]]; then
      seatbelt_run_labels=("${tag_labels[@]}")
      echo "bazel-acceptance: ${#tag_labels[@]} non-hermetic seatbelt test(s) run after the hermetic ones, outside Bazel's sandbox (--config=seatbelt)"
      continue
    fi
    echo "bazel-acceptance: ${#tag_labels[@]} non-hermetic ${tag} test(s) are built here but NOT run — run them with bazel test --config=${tag} ${tag_labels[*]}"
  done
fi

build_rc=0
run_bazel build --keep_going -- "${all_labels[@]}" || build_rc=$?
test_rc=0
if [[ ${#unique_tests[@]} -gt 0 ]]; then
  # A missing target fails the build above without failing the ones that exist: still run them.
  run_bazel test --keep_going -- "${unique_tests[@]}" || test_rc=$?
fi
if [[ ${#seatbelt_run_labels[@]} -gt 0 ]]; then
  run_bazel test --config=seatbelt --keep_going -- "${seatbelt_run_labels[@]}"
fi

if [[ $build_rc -ne 0 || $test_rc -ne 0 ]]; then
  echo "bazel-acceptance: ✗ ${#lists[@]} list(s) checked (build rc=$build_rc, test rc=$test_rc)" >&2
  exit 1
fi
echo "bazel-acceptance: ✓ ${#lists[@]} list(s) pass"
