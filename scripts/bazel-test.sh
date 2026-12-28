#!/usr/bin/env bash
# Run Rust tests with Bazel, asked for the way cargo is asked. `./test` and `./verify` call it.
#
#   scripts/bazel-test.sh                                  every hermetic test
#   scripts/bazel-test.sh -p tddy-core -p tddy-fs          every hermetic test of the packages
#   scripts/bazel-test.sh -p tddy-fs --test atomic_write   one integration test (tests/atomic_write.rs)
#   scripts/bazel-test.sh -p tddy-core --lib               the in-crate tests only
#   scripts/bazel-test.sh -p tddy-core -- parses_a_plan    only tests whose name contains it
#
# What follows `--` goes to every test binary (--ignored, --nocapture, --exact, --test-threads=1, …),
# and RUST_LOG and RUST_BACKTRACE reach the tests. "Hermetic" leaves out what Bazel tags
# `nonhermetic`, and the files a BUILD.bazel lists in `excluded_tests` are not built at all. A result
# Bazel has cached is printed, not run again.
#
# Output goes to the terminal and to .verify-result.txt. The exit status is Bazel's, except that a name
# filter which matched no test anywhere fails: a green run of nothing is the wrong answer. `--test`
# naming a file this leaves out also says why, and how to run it. Exit 2 for an argument this does not
# take or a package or test that does not exist (Bazel not run).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RESULT="$ROOT/.verify-result.txt"

# A run that is refused must not leave the previous run's result to be read as its own.
rm -f "$RESULT"

refuse() {
  echo "bazel-test: $1" >&2
  echo "usage: scripts/bazel-test.sh [-p <package>]... [--test <name>]... [--lib] [--no-fail-fast]" \
    "[<filter>] [-- <test binary arguments>]" >&2
  exit 2
}

packages=()
integration_tests=()
lib_only=false
filters=()
test_args=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    -p | --package)
      [[ $# -ge 2 ]] || refuse "$1 needs a package name"
      packages+=("$2")
      shift
      ;;
    -p?*) packages+=("${1#-p}") ;;
    --package=*) packages+=("${1#--package=}") ;;
    --test)
      [[ $# -ge 2 ]] || refuse "--test needs the name of a file under tests/"
      integration_tests+=("$2")
      shift
      ;;
    --test=*) integration_tests+=("${1#--test=}") ;;
    --lib) lib_only=true ;;
    # What Bazel does anyway: every target is run, whatever failed before it.
    --no-fail-fast) ;;
    --)
      shift
      break
      ;;
    -*) refuse "cargo's $1 has no Bazel equivalent here" ;;
    *)
      filters+=("$1")
      test_args+=("--test_arg=$1")
      ;;
  esac
  shift
done

# The rest is for the test binaries. A word that is neither an option nor an option's value picks tests
# by name, as `--skip`'s value does not.
takes_value=false
listing=false
for arg in "$@"; do
  test_args+=("--test_arg=$arg")
  if [[ "$takes_value" == true ]]; then
    takes_value=false
    continue
  fi
  case "$arg" in
    --skip | --test-threads | --logfile | --color | --format | --shuffle-seed | -Z) takes_value=true ;;
    --list) listing=true ;;
    -*) ;;
    *) filters+=("$arg") ;;
  esac
done

# The Bazel packages of the Cargo packages named.
directories=()
if [[ ${#packages[@]} -gt 0 ]]; then
  labels="$("$ROOT/scripts/bazel-package.sh" "${packages[@]}")" || exit $?
  while IFS= read -r label; do
    directories+=("$label")
  done <<<"$labels"
fi

targets=()
if [[ "$lib_only" == true ]]; then
  [[ ${#packages[@]} -gt 0 ]] || refuse "--lib needs -p"
  for index in "${!packages[@]}"; do
    targets+=("${directories[$index]}:${packages[$index]}-unit")
  done
fi
if [[ ${#integration_tests[@]} -gt 0 ]]; then
  # With one package the target is named as asked, and Bazel says when there is none. With several, or
  # none, as with cargo, the test runs in those that have the file.
  candidates=(${directories[@]+"${directories[@]}"})
  if [[ ${#candidates[@]} -eq 0 ]]; then
    labels="$("$ROOT/scripts/bazel-package.sh" --all)" || exit $?
    while IFS= read -r label; do
      candidates+=("$label")
    done <<<"$labels"
  fi
  for name in "${integration_tests[@]}"; do
    found=false
    for candidate in "${candidates[@]}"; do
      if [[ ${#packages[@]} -eq 1 || -f "$ROOT/${candidate#//}/tests/$name.rs" ]]; then
        targets+=("$candidate:test-$name")
        found=true
      fi
    done
    [[ "$found" == true ]] || refuse "no tests/$name.rs in ${packages[*]:-any package}"
  done
fi
if [[ ${#targets[@]} -eq 0 ]]; then
  if [[ ${#directories[@]} -eq 0 ]]; then
    targets=("//...")
  else
    for directory in "${directories[@]}"; do
      targets+=("$directory:all")
    done
  fi
fi

# `--test` asks for `:test-<name>`. A file that needs a host capability has `:nonhermetic-test-<name>`
# instead, and one in `excluded_tests` has no target: Bazel only says "no such target" of either.
explain_left_out() {
  local target package name rule tag
  for target in "${targets[@]}"; do
    [[ "$target" == *:test-* ]] || continue
    package="${target%%:*}"
    name="${target#*:test-}"
    [[ -f "$ROOT/${package#//}/tests/$name.rs" ]] || continue
    grep -qF "no such target '$target'" "$RESULT" || continue
    rule="$("$ROOT/scripts/bazel-run.sh" query --output=build "$package:nonhermetic-test-$name" 2>/dev/null)" || rule=""
    tag="$(grep -o 'tags = \[[^]]*\]' <<<"$rule" | grep -o '"[^"]*"' | tr -d '"' |
      grep -vxE 'external|no-sandbox|nonhermetic' | head -n 1 || true)"
    if [[ -n "$tag" ]]; then
      echo "bazel-test: tests/$name.rs of $package needs a host capability, so it is not in this run." \
        "Run it with: bazel test --config=$tag $package:nonhermetic-test-$name" \
        "(docs/dev/guides/bazel.md, Non-hermetic tests)"
    else
      echo "bazel-test: tests/$name.rs of $package is not built by Bazel (excluded_tests in its BUILD.bazel)"
    fi
  done
}

environment=()
for name in RUST_LOG RUST_BACKTRACE; do
  [[ -z "${!name:-}" ]] || environment+=("--test_env=$name=${!name}")
done

status=0
"$ROOT/scripts/bazel-run.sh" test --keep_going --test_output=all --test_tag_filters=-nonhermetic,-web \
  ${environment[@]+"${environment[@]}"} ${test_args[@]+"${test_args[@]}"} "${targets[@]}" 2>&1 |
  tee "$RESULT" || {
  status=${PIPESTATUS[0]}
  [[ "$status" -ne 0 ]] || status=1
}
if [[ "$status" -ne 0 ]]; then
  explain_left_out | tee -a "$RESULT" >&2
  exit "$status"
fi

# Bazel passes a test target whose binary was told to run nothing, so a mistyped name is green. A test
# that matched and is ignored counts: it exists, and the output says it did not run.
if [[ ${#filters[@]} -gt 0 && "$listing" == false ]]; then
  matched="$(awk '/^test result: / {
    for (i = 2; i <= NF; i++) if ($i == "passed;" || $i == "failed;" || $i == "ignored;") count += $(i - 1)
  } END { print count + 0 }' "$RESULT")"
  if [[ "$matched" -eq 0 ]]; then
    echo "bazel-test: no test matched '${filters[*]}' in ${targets[*]}: nothing ran. Tests that need a" \
      "host capability, and files in a BUILD.bazel's excluded_tests, are not in this run." |
      tee -a "$RESULT" >&2
    exit 1
  fi
fi
