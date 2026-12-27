#!/usr/bin/env bash
# Run the tests that need QEMU, through Bazel.
#
#   scripts/bazel-vm-tests.sh --list
#   scripts/bazel-vm-tests.sh <suite> [--expect <passed>] [--filter <test name>]
#   scripts/bazel-vm-tests.sh --all [--expect <passed>] [--filter <test name>]
#   scripts/bazel-vm-tests.sh --qemu-img [--expect <passed>] [--filter <test name>]
#
# The targets are the `qemu-test` lines of bazel/acceptance/; a test file's own `#[ignore]`s say which
# of two sets it is in (a file holding both is in both):
#
#   suites      files with `#[ignore]`d tests. They boot guests or build images, and need a cloud
#               image. `<suite>` runs one, `--all` every one, each with `--ignored`.
#   --qemu-img  files with tests that are not ignored: they boot no guest.
#
# One target at a time and one test at a time (guests bind fixed host ports), output streamed. On
# Linux the tests start the QEMU Bazel provides (//bazel:qemu): scripts/bazel-qemu.sh builds it and
# its bin directory goes first on the PATH they get, with the caller's PATH behind it, because
# xorriso and ssh still come from the shell the script is run from. On macOS the module has no QEMU
# and the dev shell's stays: run the script through ./dev for it.
#
# For a suite, TDDY_CLOUDINIT_BASE_IMAGE must name a cloud image on disk. TDDY_PREBUILT_DIST_DIR,
# TDDY_VM_CONSOLE_LOG_DIR and the other variables below are passed on to the tests, and
# TDDY_VM_REPO_ROOT tells the test kit where the repository is.
#
# A run that proved nothing is a failure: every target must report at least one passed test (with
# `--filter`, the run as a whole must), no result may be a cached one, no test may say it is skipping,
# and with `--expect` exactly that many tests must pass.
#
# Exit status: 0 every test passed (and with --expect exactly that many); 1 otherwise; 2 a wrong argument.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BAZEL="$ROOT/scripts/bazel-run.sh"

# A guest bake and boot takes minutes. The suites that compile the workspace inside a guest allow hours
# for it (three to bake the builder, four for ./release).
TIMEOUT_SECONDS=5400
GUEST_BUILD_TIMEOUT_SECONDS=36000
SUITES_THAT_BUILD_IN_A_GUEST=" tddy_host_vm_acceptance vm_cgroups_acceptance vm_workspace_tool_sandbox_acceptance "

# What a test is given of the caller's environment, when it is set.
PASSED_ON=(RUST_LOG RUST_BACKTRACE TDDY_VM_BUILD_TOOLCHAIN TDDY_TDDY_HOST_PREPARED_BASE BUILDROOT_DIR DOCKER_HOST)
# The same, where a relative path is the caller's: the tests run in Bazel's runfiles.
PASSED_ON_AS_PATHS=(TDDY_PREBUILT_DIST_DIR TDDY_VM_CONSOLE_LOG_DIR TDDY_VM_UEFI_CODE)

usage() {
  echo "usage: scripts/bazel-vm-tests.sh --list | (<suite> | --all | --qemu-img) [--expect <passed>] [--filter <test name>]" >&2
}

refuse() {
  echo "bazel-vm-tests: $1" >&2
  usage
  exit 2
}

fail() {
  echo "bazel-vm-tests: $1" >&2
  exit 1
}

absolute() {
  case "$1" in
    /*) printf '%s' "$1" ;;
    *) printf '%s' "$PWD/$1" ;;
  esac
}

# The labels of every qemu target the acceptance lists name, each once.
qemu_labels() {
  awk '{ sub(/#.*/, "") }
    $1 == "qemu-test" && NF == 2 { print $2 }
    $1 == "nonhermetic-test" && $2 == "qemu" && NF == 3 { print $3 }' "$ROOT"/bazel/acceptance/*.txt | sort -u
}

package_of() { local path="${1#//packages/}"; printf '%s' "${path%%:*}"; }
suite_of() { printf '%s' "${1##*:nonhermetic-test-}"; }

# `<tests> <ignored tests>` of a target's test file.
counts_of() {
  local source
  source="$ROOT/packages/$(package_of "$1")/tests/$(suite_of "$1").rs"
  [[ -f "$source" ]] || fail "$1 is in bazel/acceptance/ but $source does not exist"
  awk '/^[[:space:]]*#\[(tokio::)?test[](]/ { tests++ }
    /^[[:space:]]*#\[ignore/ { ignored++ }
    END { print tests + 0, ignored + 0 }' "$source"
}

set_name=""
expected=""
filter=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --expect | --filter)
      [[ $# -ge 2 && -n "$2" ]] || refuse "$1 needs a value"
      if [[ "$1" == --expect ]]; then
        [[ "$2" =~ ^[1-9][0-9]*$ ]] || refuse "--expect takes a number of tests, not '$2'"
        expected="$2"
      else
        filter="$2"
      fi
      shift
      ;;
    --list | --all | --qemu-img | [!-]*)
      [[ -z "$set_name" ]] || refuse "name one suite or set, not '$set_name' and '$1'"
      set_name="$1"
      ;;
    *) refuse "unknown argument: $1" ;;
  esac
  shift
done
[[ -n "$set_name" ]] || refuse "name a suite, --all, --qemu-img or --list"

suite_labels=()
qemu_img_labels=()
while IFS= read -r label; do
  counts="$(counts_of "$label")"
  read -r tests ignored <<<"$counts"
  [[ "$tests" -gt 0 ]] || fail "$label: no #[test] or #[tokio::test] in its source, so it is in neither set and would never run"
  if [[ "$ignored" -gt 0 ]]; then suite_labels+=("$label"); fi
  if [[ "$tests" -gt "$ignored" ]]; then qemu_img_labels+=("$label"); fi
done < <(qemu_labels)
[[ ${#suite_labels[@]} -gt 0 ]] || fail "bazel/acceptance/ names no VM suite"

labels=()
harness=(--test-threads=1 --nocapture)
case "$set_name" in
  --list)
    for label in "${suite_labels[@]}"; do
      echo "$(package_of "$label") $(suite_of "$label")"
    done
    exit 0
    ;;
  --qemu-img)
    [[ ${#qemu_img_labels[@]} -gt 0 ]] || fail "bazel/acceptance/ names no qemu-img target"
    labels=("${qemu_img_labels[@]}")
    ;;
  --all)
    labels=("${suite_labels[@]}")
    harness=(--ignored "${harness[@]}")
    ;;
  *)
    for label in "${suite_labels[@]}"; do
      if [[ "$(suite_of "$label")" == "$set_name" ]]; then labels=("$label"); fi
    done
    [[ ${#labels[@]} -gt 0 ]] || refuse "no suite '$set_name' (--list shows them)"
    harness=(--ignored "${harness[@]}")
    ;;
esac
[[ -z "$filter" ]] || harness+=("$filter")

environment=("HOME=$HOME" "TDDY_VM_REPO_ROOT=$ROOT")
if [[ "$set_name" != --qemu-img ]]; then
  image="${TDDY_CLOUDINIT_BASE_IMAGE:-}"
  [[ -n "$image" ]] || fail "TDDY_CLOUDINIT_BASE_IMAGE is not set. Point it at a cloud image already on disk; nothing is downloaded."
  [[ -f "$image" ]] || fail "no such image: $image"
  environment+=("TDDY_CLOUDINIT_BASE_IMAGE=$(absolute "$image")")
fi
for name in "${PASSED_ON[@]}"; do
  [[ -z "${!name:-}" ]] || environment+=("$name=${!name}")
done
for name in "${PASSED_ON_AS_PATHS[@]}"; do
  [[ -z "${!name:-}" ]] || environment+=("$name=$(absolute "${!name}")")
done

# On Linux the tests start the QEMU of //bazel:qemu, first on the PATH they get; the caller's PATH
# follows, because xorriso, ssh and ssh-keygen still come from the shell the script runs from. On
# macOS scripts/bazel-qemu.sh prints nothing and the dev shell's QEMU stays first. After every
# argument check, so a refused run builds no QEMU.
qemu_bin_dir="$("$ROOT/scripts/bazel-qemu.sh")" || fail "finding Bazel's QEMU failed; see the output above"
test_path="$PATH"
[[ -z "$qemu_bin_dir" ]] || test_path="$qemu_bin_dir:$PATH"
environment=("PATH=$test_path" "${environment[@]}")

timeout="$TIMEOUT_SECONDS"
for label in "${labels[@]}"; do
  [[ "$SUITES_THAT_BUILD_IN_A_GUEST" != *" $(suite_of "$label") "* ]] || timeout="$GUEST_BUILD_TIMEOUT_SECONDS"
done

args=(
  test
  --config=qemu
  --local_test_jobs=1
  --test_output=streamed
  # The `ci` config turns colour on, and a coloured `(cached) PASSED` slips past the check below.
  --color=no
  --curses=no
  "--test_timeout=$timeout"
  --nocache_test_results
  --keep_going
)
for entry in "${environment[@]}"; do
  args+=("--test_env=$entry")
done
for arg in "${harness[@]}"; do
  args+=("--test_arg=$arg")
done

log="$(mktemp)"
trap 'rm -f "$log"' EXIT
status=0
"$BAZEL" "${args[@]}" "${labels[@]}" 2>&1 | tee "$log" || status=$?

[[ "$status" -eq 0 ]] || fail "bazel test failed (exit $status)"

if grep -qE 'skipping production test|^[Ss]kip(ping)?:' "$log"; then
  fail "a test says it is skipping: a skipped test proved nothing"
fi
if grep -qE '\(cached\) +PASSED' "$log"; then
  fail "Bazel printed a cached result: nothing ran for it"
fi

# The harness' own summary, one a test binary: `test result: ok. 6 passed; 0 failed; …`.
read -r binaries passed empty <<<"$(awk '/^test result: / {
    binaries++
    for (i = 2; i <= NF; i++) if ($i == "passed;") { passed += $(i - 1); if ($(i - 1) == 0) empty++ }
  } END { print binaries + 0, passed + 0, empty + 0 }' "$log")"

if [[ -n "$expected" && "$passed" -ne "$expected" ]]; then
  fail "expected $expected passing tests, got $passed. If tests were added or removed on purpose, change the number given to --expect (\`expected_passing\` in .github/workflows/vm-tests.yml)"
fi
[[ "$passed" -gt 0 ]] || fail "no test passed: nothing ran"
if [[ -z "$filter" ]]; then
  [[ "$binaries" -eq ${#labels[@]} ]] || fail "${#labels[@]} target(s) were asked for and $binaries reported a result"
  [[ "$empty" -eq 0 ]] || fail "$empty target(s) ran no test"
fi
echo "bazel-vm-tests: $passed test(s) passed in $binaries target(s)"
