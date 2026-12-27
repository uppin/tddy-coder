#!/usr/bin/env bash
# Lint Rust with Bazel: clippy with every warning denied, and rustfmt.
#
#   scripts/bazel-lint.sh                       every Rust target (//...)
#   scripts/bazel-lint.sh //packages/tddy-core/...
#   scripts/bazel-lint.sh --targets-from <file>  the targets the file names, one label a line
#   scripts/bazel-lint.sh --fix-format [<label>...]   rewrite instead of check formatting
#   scripts/bazel-lint.sh --list-uncovered      the Rust files no Bazel target declares, without Bazel
#
# Before the real run each target of tools/lint-canary/canaries.txt is linted alone and must be
# rejected for its one violation and nothing else: a lint that accepts a known violation would accept a
# real one. Then one `bazel build --config=lint --config=format` covers every Rust rule that
# `bazel cquery` finds in what was asked for, the canaries apart. Never a wildcard build: that skips
# `manual` targets, and the build scripts are `manual`. A target this host cannot build
# (`target_compatible_with`) is named and left out: Bazel would skip it and report success, so a run
# that can build none of its targets fails.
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
# What `cquery` prints for each configured target: its label, and whether this host cannot build it.
LABEL_AND_INCOMPATIBLE='str(target.label) + " " + str("IncompatiblePlatformProvider" in providers(target))'
# Bazel's exit status for "a target did not build". Any other failure says nothing about a canary.
BUILD_FAILED=1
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

# `bazel run` hands its command line to `bash -c` as one string, which the kernel caps at 128 KiB
# ("Argument list too long"), so thousands of files or labels go a batch at a time.
ITEMS_PER_RUN=200

# `in_batches <command>... :: <item>...` runs the command on every batch, so all findings show.
in_batches() {
  local command=() items first status=0
  while [[ "$1" != :: ]]; do
    command+=("$1")
    shift
  done
  shift
  items=("$@")
  for ((first = 0; first < ${#items[@]}; first += ITEMS_PER_RUN)); do
    "${command[@]}" "${items[@]:first:ITEMS_PER_RUN}" || status=1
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
  local label expected output status checked=0
  while IFS=$'\t' read -r label expected || [[ -n "$label" ]]; do
    [[ "$label" == //* ]] || continue
    [[ -n "$expected" ]] || die "$CANARIES names no finding for $label"
    status=0
    output="$(run_bazel build --config=lint --config=format --keep_going --color=no "$label" </dev/null 2>&1)" || status=$?
    expect_rejection "$label" "$(without_colour <<<"$output")" "$status" "$expected"
    checked=$((checked + 1))
    echo "bazel-lint: rejected, as it must be: $label"
  done <"$CANARIES"
  [[ $checked -gt 0 ]] || die "$CANARIES names no canary, so nothing shows that the lint can fail"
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
    [[ -f "$ROOT/$member/BUILD.bazel" ]] || die "$member has no BUILD.bazel, so nothing in it is linted"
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
from_file=false
targets=()
while [[ $# -gt 0 ]]; do
  arg="$1"
  shift
  case "$arg" in
    --fix-format) fix_format=true ;;
    --targets-from)
      [[ $# -gt 0 && -r "$1" ]] || die "--targets-from needs a readable file"
      while IFS= read -r label; do [[ -z "$label" ]] || targets+=("$label"); done <"$1"
      # Never fall through to everything: an empty file asks for nothing.
      [[ ${#targets[@]} -gt 0 ]] || die "$1 names no target"
      from_file=true
      shift
      ;;
    --list-uncovered)
      uncovered_files
      exit 0
      ;;
    -*)
      echo "usage: scripts/bazel-lint.sh [--fix-format] [--targets-from <file>] [<label>...] | --list-uncovered" >&2
      exit 2
      ;;
    *) targets+=("$arg") ;;
  esac
done

everything=false
if [[ ${#targets[@]} -eq 0 ]]; then
  everything=true
  targets=(//...)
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

canaries="$(awk -F'\t' '/^\/\// { print $1 }' "$CANARIES" | tr '\n' ' ')"
asked_for="kind(\"$RUST_RULES\", set(${targets[*]})) except set($canaries)"
# The expression goes through a file: one argument is capped at 128 KiB, and a change low in the tree
# reaches thousands of labels.
query_file="$(mktemp)"
trap 'rm -f "$query_file"' EXIT
printf '%s\n' "$asked_for" >"$query_file"
listing="$(run_bazel cquery --query_file="$query_file" \
  --config=lint --config=format --color=no --output=starlark --starlark:expr="$LABEL_AND_INCOMPATIBLE")" ||
  die "Bazel could not list the Rust targets of: ${targets[*]}"

# `found` is every Rust rule, `linted` what this host can build (a label listed once per configuration).
found=()
linted=()
skipped=()
while read -r label incompatible; do
  [[ -n "$label" ]] || continue
  found+=("$label")
  if [[ "$incompatible" == False ]]; then linted+=("$label"); else skipped+=("$label"); fi
done < <(sed 's/^@@//' <<<"$listing" | sort -k1,1 -k2,2 | awk '!seen[$1]++')

[[ ${#found[@]} -gt 0 ]] || die "no Rust target in: ${targets[*]}"
if [[ ${#skipped[@]} -gt 0 ]]; then
  echo "bazel-lint: this host cannot build ${#skipped[@]} Rust target(s), so they are not linted:"
  printf '  %s\n' "${skipped[@]}"
fi
# A change may touch code for another platform only, which is no fault of the change.
if [[ ${#linted[@]} -eq 0 && "$from_file" == true ]]; then
  echo "bazel-lint: every target asked for is for another platform, so nothing was linted"
  exit 0
fi
[[ ${#linted[@]} -gt 0 ]] || die "nothing was linted: this host can build no Rust target of: ${targets[*]}"

# Only the `srcs` of the targets listed, which is what the check reads. Not rules_rust's rustfmt runner:
# it also rewrites the Rust files a target merely holds as data, test fixtures among them.
if [[ "$fix_format" == true ]]; then
  printf '%s\n' "kind(\"source file\", labels(srcs, $asked_for))" >"$query_file"
  labels="$(run_bazel query --query_file="$query_file" --output=label)" ||
    die "Bazel could not list the sources of: ${targets[*]}"
  sources=()
  while IFS= read -r label; do
    [[ "$label" == //*.rs ]] || continue
    file="${label#//}"
    file="${file/:/\/}"
    sources+=("$ROOT/${file#/}")
  done <<<"$labels"
  [[ ${#sources[@]} -gt 0 ]] || die "no Rust source to rewrite in: ${targets[*]}"
  if [[ "$everything" == true ]]; then
    sources+=("${roots[@]}")
  fi
  in_batches toolchain_rustfmt :: "${sources[@]}" || die "rustfmt could not rewrite"
fi

echo "bazel-lint: linting ${#linted[@]} Rust target(s)"
status=0
run_bazel build --config=lint --config=format --keep_going -- "${linted[@]}" || status=1
if [[ "$everything" == true ]]; then
  in_batches toolchain_rustfmt --check :: "${roots[@]}" || status=1
  unseen="$(uncovered_files)"
  echo "bazel-lint: clippy did not see $(grep -c . <<<"$unseen" || true) Rust file(s) that no Bazel target declares (--list-uncovered names them)"
fi

if [[ $status -ne 0 ]]; then
  echo "bazel-lint: findings above (rewrite the formatting with scripts/bazel-lint.sh --fix-format)" >&2
  exit 1
fi
echo "bazel-lint: clean"
