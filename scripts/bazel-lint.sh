#!/usr/bin/env bash
# Lint Rust with Bazel: clippy with every warning denied, and rustfmt.
#
#   scripts/bazel-lint.sh                       every Rust target (//...)
#   scripts/bazel-lint.sh //packages/tddy-core/...
#   scripts/bazel-lint.sh --fix-format [<label>...]   rewrite instead of check formatting
#
# Before the real run each target of tools/lint-canary/canaries.txt is linted alone and must be
# rejected for its one violation and nothing else: a lint that accepts a known violation would accept a
# real one. Then one `bazel build --config=lint --config=format` covers the targets asked for
# (`.bazelrc` defines both), with the build scripts among them, whose targets `//...` leaves out.
#
# A run over everything also format-checks, as `cargo fmt` would, the test, example, bench and build
# script roots of every workspace member: rustfmt follows their modules, so a file that no Bazel target
# declares (an excluded test) is checked too. Clippy sees only what a Bazel target declares.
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

die() {
  echo "bazel-lint: $*" >&2
  exit 1
}

run_bazel() { "$ROOT/scripts/bazel-run.sh" "$@"; }

# rustfmt of the Rust toolchain Bazel builds with, on files named by absolute path.
toolchain_rustfmt() {
  run_bazel run @rules_rust//tools/upstream_wrapper:rustfmt -- --edition 2021 "$@"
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

# The crate roots cargo finds by convention beside each member's library and binaries.
roots_outside_the_library() {
  local member file
  sed -n '/^members = \[/,/^\]/p' "$ROOT/Cargo.toml" | sed -n 's/^ *"\([^"]*\)",.*/\1/p' |
    while IFS= read -r member; do
      for file in "$ROOT/$member"/{tests,benches,examples}/*.rs "$ROOT/$member/build.rs"; do
        [[ ! -f "$file" ]] || printf '%s\n' "$file"
      done
    done
}

fix_format=false
targets=()
for arg in "$@"; do
  case "$arg" in
    --fix-format) fix_format=true ;;
    -*)
      echo "usage: scripts/bazel-lint.sh [--fix-format] [<label>...]" >&2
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
    toolchain_rustfmt "${roots[@]}"
  fi
fi

# A build script's binary is `manual`, so a wildcard build skips it and it has to be named.
build_scripts="$(run_bazel query "filter(\"-build-script_\$\", kind(\"rust_binary rule\", set(${targets[*]})))" --output=label)"
while IFS= read -r label; do
  [[ -z "$label" ]] || targets+=("$label")
done <<<"$build_scripts"

status=0
run_bazel build --config=lint --config=format --keep_going -- "${targets[@]}" || status=1
if [[ "$everything" == true ]]; then
  toolchain_rustfmt --check "${roots[@]}" || status=1
fi

if [[ $status -ne 0 ]]; then
  echo "bazel-lint: findings above (rewrite the formatting with scripts/bazel-lint.sh --fix-format)" >&2
  exit 1
fi
echo "bazel-lint: clean"
