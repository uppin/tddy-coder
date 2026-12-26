#!/usr/bin/env bash
# Lint Rust with Bazel: clippy with every warning denied, and rustfmt.
#
#   scripts/bazel-lint.sh                       every Rust target (//...)
#   scripts/bazel-lint.sh //packages/tddy-core/...
#   scripts/bazel-lint.sh --fix-format [<label>...]   rewrite instead of check formatting
#   scripts/bazel-lint.sh --list-uncovered      the Rust files no Bazel target declares, without Bazel
#
# Before the real run each target of tools/lint-canary/canaries.txt is linted alone and must be
# rejected for its one violation and nothing else: a lint that accepts a known violation would accept a
# real one. Then one `bazel build --config=lint --config=format` covers every Rust rule that
# `bazel query` finds in what was asked for, the canaries apart. Never a wildcard build: that skips
# `manual` targets, and the build scripts are `manual`.
#
# A run over everything also format-checks, as `cargo fmt` would, the test, example, bench and build
# script roots of every workspace member: rustfmt follows their modules, so a file that no Bazel target
# declares (an excluded test) is checked too. Clippy sees only what a target declares, so the run names
# how many files that leaves out.
#
# Exit status: 0 clean; 1 a finding, or a canary that passed (named on stderr); 2 usage.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CANARIES="$ROOT/tools/lint-canary/canaries.txt"
CANARY_SOURCE="$ROOT/tools/lint-canary/unformatted.rs"
# Bazel's exit status for "a target did not build". Any other failure says nothing about a canary.
BUILD_FAILED=1
# What rustfmt_aspect's targets hold, for --fix-format: every Rust target but the canaries.
EVERY_FORMATTED_TARGET=(//packages/...:all //tools/flat-dependencies:all //tools/release-canary:all)

# The rules the two aspects read. A `cargo_build_script`'s runfiles wrapper is not one.
RUST_RULES='rust_(library|binary|test|proc_macro|shared_library|static_library) rule'

die() {
  echo "bazel-lint: $*" >&2
  exit 1
}

run_bazel() { "$ROOT/scripts/bazel-run.sh" "$@"; }

# rustfmt of the Rust toolchain Bazel builds with, on files named by absolute path.
toolchain_rustfmt() {
  run_bazel run @rules_rust//tools/upstream_wrapper:rustfmt -- --edition 2021 "$@"
}

# Over every root, a batch at a time: `bazel run` hands its command line to `bash -c` as one string,
# which the kernel caps at 128 KiB ("Argument list too long"). Every batch runs, so all findings show.
ROOTS_PER_RUN=200
rustfmt_roots() {
  local first status=0
  for ((first = 0; first < ${#roots[@]}; first += ROOTS_PER_RUN)); do
    toolchain_rustfmt "$@" "${roots[@]:first:ROOTS_PER_RUN}" || status=1
  done
  return "$status"
}

without_colour() { sed $'s/\x1b\\[[0-9;]*m//g'; }

# Fails unless the run that produced `$2`, ending with status `$3`, rejected `$1` for exactly the one
# finding holding the text `$4`.
expect_rejection() {
  local canary="$1" output="$2" status="$3" expected="$4" findings
  if [[ $status -eq 0 ]]; then
    die "the lint accepted the canary $canary, so it would accept the real thing"
  fi
  findings="$(grep -E '^(error(\[E[0-9]+\])?: |Diff in )' <<<"$output" | grep -v '^error: aborting due to' || true)"
  if [[ $status -ne $BUILD_FAILED || "$findings" != *"$expected"* || $(grep -c . <<<"$findings") -ne 1 ]]; then
    printf '%s\n' "$output" >&2
    die "the canary $canary was not rejected for its one violation alone (expected one finding: $expected)"
  fi
}

check_canaries() {
  local label expected output status
  while IFS=$'\t' read -r label expected || [[ -n "$label" ]]; do
    [[ "$label" == //* ]] || continue
    [[ -n "$expected" ]] || die "$CANARIES names no finding for $label"
    status=0
    output="$(run_bazel build --config=lint --config=format --keep_going --color=no "$label" </dev/null 2>&1)" || status=$?
    expect_rejection "$label" "$(without_colour <<<"$output")" "$status" "$expected"
    echo "bazel-lint: rejected, as it must be: $label"
  done <"$CANARIES"
}

# The second way formatting is checked has its own canary: the same file, handed to rustfmt.
check_rustfmt_canary() {
  local output status=0
  output="$(toolchain_rustfmt --check "$CANARY_SOURCE" </dev/null 2>&1)" || status=$?
  expect_rejection "$CANARY_SOURCE" "$(without_colour <<<"$output")" "$status" "Diff in"
  echo "bazel-lint: rejected, as it must be: rustfmt over ${CANARY_SOURCE#"$ROOT/"}"
}

members() {
  sed -n '/^members = \[/,/^\]/p' "$ROOT/Cargo.toml" | sed -n 's/^ *"\([^"]*\)",.*/\1/p'
}

# The crate roots cargo finds by convention beside a member's library and binaries, relative to it.
roots_of() {
  local file
  for file in "$ROOT/$1"/{tests,benches,examples}/*.rs "$ROOT/$1/build.rs"; do
    [[ ! -f "$file" ]] || printf '%s\n' "${file#"$ROOT/$1/"}"
  done
}

# Those of every member, by absolute path.
roots_outside_the_library() {
  local member file
  for member in $(members); do
    for file in $(roots_of "$member"); do printf '%s\n' "$ROOT/$member/$file"; done
  done
}

# Of those, the ones no Bazel target declares, so clippy never sees them: what the member's BUILD.bazel
# lists as `excluded_tests`, and an example, bench or build script it does not name.
uncovered_files() {
  local member file build excluded
  for member in $(members); do
    build="$(sed 's/#.*//' "$ROOT/$member/BUILD.bazel")"
    excluded="$(awk '/excluded_tests *=/ { open = 1 } open { print } open && /\]/ { open = 0 }' <<<"$build")"
    for file in $(roots_of "$member"); do
      case "$file" in
        tests/*) [[ "$excluded" == *"\"$file\""* ]] || continue ;;
        build.rs) [[ "$build" != *"build_script = True"* && "$build" != *'"build.rs"'* ]] || continue ;;
        *) [[ "$build" != *"\"$file\""* ]] || continue ;;
      esac
      printf '%s\n' "$member/$file"
    done
  done
}

fix_format=false
targets=()
for arg in "$@"; do
  case "$arg" in
    --fix-format) fix_format=true ;;
    --list-uncovered)
      uncovered_files
      exit 0
      ;;
    -*)
      echo "usage: scripts/bazel-lint.sh [--fix-format] [<label>...] | --list-uncovered" >&2
      exit 2
      ;;
    *) targets+=("$arg") ;;
  esac
done

everything=false
if [[ ${#targets[@]} -eq 0 ]]; then
  everything=true
  targets=(//...)
  formatted=("${EVERY_FORMATTED_TARGET[@]}")
else
  formatted=("${targets[@]}")
fi

roots=()
if [[ "$everything" == true ]]; then
  while IFS= read -r root; do roots+=("$root"); done < <(roots_outside_the_library)
  [[ ${#roots[@]} -gt 0 ]] || die "found no test, example or build script root under the members of Cargo.toml"
fi

check_canaries
if [[ "$everything" == true ]]; then
  check_rustfmt_canary
fi

if [[ "$fix_format" == true ]]; then
  run_bazel run @rules_rust//:rustfmt -- "${formatted[@]}"
  if [[ "$everything" == true ]]; then
    rustfmt_roots
  fi
fi

canaries="$(awk -F'\t' '/^\/\// { print $1 }' "$CANARIES" | tr '\n' ' ')"
found="$(run_bazel query "kind(\"$RUST_RULES\", set(${targets[*]})) except set($canaries)" --output=label)"
linted=()
while IFS= read -r label; do
  [[ -z "$label" ]] || linted+=("$label")
done <<<"$found"
[[ ${#linted[@]} -gt 0 ]] || die "no Rust target in: ${targets[*]}"
echo "bazel-lint: linting ${#linted[@]} Rust target(s)"

status=0
# Named one by one, a target this host cannot build (tddy-desktop off macOS) fails the analysis unless
# skipped; Bazel names each one it skips.
run_bazel build --config=lint --config=format --keep_going --skip_incompatible_explicit_targets \
  -- "${linted[@]}" || status=1
if [[ "$everything" == true ]]; then
  rustfmt_roots --check || status=1
  uncovered="$(uncovered_files | grep -c . || true)"
  echo "bazel-lint: clippy did not see $uncovered Rust file(s) that no Bazel target declares (--list-uncovered names them)"
fi

if [[ $status -ne 0 ]]; then
  echo "bazel-lint: findings above (rewrite the formatting with scripts/bazel-lint.sh --fix-format)" >&2
  exit 1
fi
echo "bazel-lint: clean"
