#!/usr/bin/env bash
#
# Runs the halves of the CI `Generated code` job that need no build, on a host without nix,
# with the tool versions bun.lock names, installed from the private npm registry:
#
#   scripts/run-ci-script-checks.sh [script-tests|generated-code]
#
# With no half named, both run. Exit 0 when green, 1 when a check failed, 2 when it could not run.
#
# Settings:
#   LOCAL_REGISTRY_URL     the npm registry to install from (default https://npm.dev.wixpress.com)
#   XDG_CACHE_HOME / HOME  where the installed tools are cached (default $HOME/.cache)

set -eu

BUN_VERSION=1.3.11

TMP_INSTALL=""
SCRATCH=""

cleanup() {
  if [ -n "$TMP_INSTALL" ]; then rm -rf "$TMP_INSTALL"; fi
  if [ -n "$SCRATCH" ]; then rm -rf "$SCRATCH"; fi
}
trap cleanup EXIT

die() {
  echo "run-ci-script-checks: $*" >&2
  exit 2
}

# --- usage and registry, before anything is installed ---

HALF="${1:-}"
case "$HALF" in
  "") HALF=all ;;
  script-tests | generated-code) ;;
  *)
    echo "usage: scripts/run-ci-script-checks.sh [script-tests|generated-code]" >&2
    exit 2
    ;;
esac

REGISTRY="${LOCAL_REGISTRY_URL:-https://npm.dev.wixpress.com}"
while [ "$REGISTRY" != "${REGISTRY%/}" ]; do REGISTRY="${REGISTRY%/}"; done
# The public registries are refused however they are written: any scheme, port or path.
REGISTRY_HOST="${REGISTRY#*://}"
REGISTRY_HOST="${REGISTRY_HOST%%/*}"
REGISTRY_HOST="${REGISTRY_HOST%%:*}"
case "$REGISTRY" in
  "") echo "LOCAL_REGISTRY_URL must be the private registry, not ''" >&2; exit 2 ;;
esac
case "$REGISTRY_HOST" in
  registry.npmjs.org | registry.yarnpkg.com)
    echo "LOCAL_REGISTRY_URL must be the private registry, not '$REGISTRY'" >&2
    exit 2
    ;;
esac

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

case "$(uname -s)/$(uname -m)" in
  Linux/x86_64) BUN_PKG=bun-linux-x64-baseline BUN_HASH=sha512-KZlf1jKtf4jai8xiQv/0XRjxVVhHnw/HtUKtLdOeQpTOQ1fQFhLoz2FGGtVRd0LVa/yiRbSz9HlWIzWlmJClng== ;;
  Linux/aarch64) BUN_PKG=bun-linux-aarch64 BUN_HASH=sha512-8XMLyRNxHF4jfLajkWt+F8UDxsWbzysyxQVMZKUXwoeGvaxB0rVd07r3YbgDtG8U6khhRFM3oaGp+CQ0whwmdA== ;;
  Darwin/arm64) BUN_PKG=bun-darwin-aarch64 BUN_HASH=sha512-/8IzqSu4/OWGRs7Fs2ROzGVwJMFTBQkgAp6sAthkBYoN7OiM4rY/CpPVs2X9w9N1W61CHSkEdNKi8HrLZKfK3g== ;;
  *) die "no pinned bun for $(uname -s) $(uname -m)" ;;
esac

# --- the tools, at the versions bun.lock names ---

TOOLS="@bufbuild/buf @bufbuild/protobuf @bufbuild/protoc-gen-es @bufbuild/protoplugin @typescript/vfs debug ms typescript"
SPECS="@oven/$BUN_PKG@$BUN_VERSION"
for name in $TOOLS; do
  version="$(awk -v name="$name" '
    BEGIN { prefix = "    \"" name "\": [\"" name "@" }
    index($0, prefix) == 1 {
      line = substr($0, length(prefix) + 1)
      sub(/".*/, "", line)
      print line
      exit
    }
  ' "$ROOT/bun.lock")"
  if [ -z "$version" ]; then
    die "bun.lock does not have $name at its top level"
  fi
  SPECS="$SPECS $name@$version"
done

CACHE_ROOT="${XDG_CACHE_HOME:-$HOME/.cache}/tddy/ci-script-tools"
KEY="$BUN_PKG-$BUN_VERSION-$(printf '%s' "$SPECS" | cksum | cut -d' ' -f1)"
TOOLS_DIR="$CACHE_ROOT/$KEY"

if [ ! -d "$TOOLS_DIR" ]; then
  if ! command -v npm >/dev/null 2>&1; then
    die "npm is needed to install the tools"
  fi
  mkdir -p "$CACHE_ROOT"
  TMP_INSTALL="$(mktemp -d "$CACHE_ROOT/.install.XXXXXX")"
  # shellcheck disable=SC2086
  npm install --prefix "$TMP_INSTALL" --ignore-scripts --no-audit --no-fund --save-exact \
    --registry="$REGISTRY" --@bufbuild:registry="$REGISTRY" --@oven:registry="$REGISTRY" --@typescript:registry="$REGISTRY" \
    $SPECS || die "npm install of $SPECS failed"

  # Every package must have come from the private registry, with an integrity bun.lock
  # (or the pinned bun hash) names -- checked before the installed bun runs once, with
  # the awk a host with npm has anyway.
  awk -v reg="$REGISTRY" -v pinned="$BUN_HASH" -v lock="$ROOT/bun.lock" '
    BEGIN {
      while ((getline line < lock) > 0) {
        while (match(line, /"sha512-[A-Za-z0-9+\/=]+"/)) {
          allowed[substr(line, RSTART + 1, RLENGTH - 2)] = 1
          line = substr(line, RSTART + RLENGTH)
        }
      }
      allowed[pinned] = 1
      bad = 0
      npkg = 0
    }
    function missing() {
      print "refused: " pkg " has no " (saw_resolved == 1 ? "integrity" : "resolved")
      bad = 1
    }
    match($0, /"node_modules\/[^"]+": \{/) {
      if (npkg > 0 && (saw_resolved != 1 || saw_integrity != 1)) missing()
      pkg = substr($0, RSTART + 14, RLENGTH - 18)
      saw_resolved = 0
      saw_integrity = 0
      npkg++
    }
    /"resolved":/ {
      saw_resolved = 1
      v = $0
      sub(/.*"resolved": "/, "", v)
      sub(/".*/, "", v)
      if (index(v, reg "/") != 1) {
        print "refused: " pkg " resolved from " v
        bad = 1
      }
    }
    /"integrity":/ {
      saw_integrity = 1
      v = $0
      sub(/.*"integrity": "/, "", v)
      sub(/".*/, "", v)
      if (!(v in allowed)) {
        print "refused: " pkg " has an integrity bun.lock does not name"
        bad = 1
      }
    }
    END {
      if (npkg == 0) {
        print "refused: the lock names no packages"
        bad = 1
      } else if (saw_resolved != 1 || saw_integrity != 1) {
        missing()
      }
      exit bad
    }
  ' "$TMP_INSTALL/package-lock.json" || die "the tools did not come from $REGISTRY alone with the locked integrity"

  mkdir -p "$TMP_INSTALL/node_modules/.bin"
  ln -s "../@oven/$BUN_PKG/bin/bun" "$TMP_INSTALL/node_modules/.bin/bun"
  mv "$TMP_INSTALL" "$TOOLS_DIR"
  TMP_INSTALL=""
fi
export PATH="$TOOLS_DIR/node_modules/.bin:$PATH"

cd "$ROOT"

# --- script-tests: the files the `CI script tests` step names ---

list_ci_script_tests() {
  awk '
    /^ *- name:/ { in_step = ($0 ~ /CI script tests/) }
    in_step {
      n = split($0, words, /[ \t]+/)
      for (i = 1; i <= n; i++)
        if (words[i] ~ /^\.\/scripts\/[A-Za-z0-9._-]+\.test\.ts$/) print words[i]
    }
  ' "$ROOT/.github/workflows/ci.yml"
}

# One script test, in a process of the pool below. Its result is a file, so a process that dies has none.
run_one() {
  file="$1"
  name="${file##*/}"
  if [ "$name" = vite-prebundle.test.ts ] && [ ! -d node_modules ]; then
    echo "NOT RUN $file: needs the packages of a full bun install; there is no node_modules in the repository root"
    echo notrun >"$SCRATCH/$name.result"
    return 0
  fi
  out="$SCRATCH/$name.out"
  if bun test --timeout 30000 "$file" >"$out" 2>&1; then
    echo pass >"$SCRATCH/$name.result"
    return 0
  fi
  report="FAILED $file
$(grep "^(fail)" "$out" || tail -n 20 "$out")"
  printf '%s\n' "$report"
  echo fail >"$SCRATCH/$name.result"
}

run_script_tests() {
  files="$(list_ci_script_tests)"
  if [ -z "$files" ]; then
    die "the step 'CI script tests' of .github/workflows/ci.yml names no script test"
  fi
  SCRATCH="$(mktemp -d "${TMPDIR:-/tmp}/ci-script-checks.XXXXXX")"
  export SCRATCH
  export -f run_one
  # Six at a time. Each in a subshell: xargs stops at once, without waiting for the others, when a process
  # it started is killed.
  printf '%s\n' "$files" | xargs -P 6 -n 1 bash -c '(run_one "$1") || :' _
  passed=0
  failed=0
  notrun=0
  for file in $files; do
    case "$(cat "$SCRATCH/${file##*/}.result" 2>/dev/null)" in
      pass) passed=$((passed + 1)) ;;
      notrun) notrun=$((notrun + 1)) ;;
      fail) failed=$((failed + 1)) ;;
      *)
        echo "FAILED $file: it ended without a result"
        failed=$((failed + 1))
        ;;
    esac
  done
  echo "script tests: $passed passed, $failed failed, $notrun not run"
  [ "$failed" -eq 0 ]
}

# --- generated-code: the checks of the CI job, after its script tests ---

# The run lines of the `generated-code` job's steps that follow its `CI script tests` step. The job
# is the one list: a check added there runs here, without a second list to drift. The steps before
# the script tests are the run's setup (the checkout, the nix shell, `bun install`); the checks
# themselves come after it.
list_generated_code_checks() {
  awk '
    /^  [A-Za-z][^ :]*:/ { in_job = ($0 == "  generated-code:"); in_scripts = 0; next }
    !in_job { next }
    /^      - / { in_scripts = ($0 ~ /name: .*CI script tests/); next }
    !in_scripts && /^        run: / { sub(/^        run: */, ""); print }
  ' "$ROOT/.github/workflows/ci.yml"
}

run_generated_code() {
  # The drift gate proves itself first, as its step does before the script tests. Then the checks of
  # the job, each on its own, and the half fails if any of them does.
  ran=0
  if ! bun test ./scripts/generated-code.test.ts; then
    ran=1
  fi
  while IFS= read -r check; do
    [ -n "$check" ] || continue
    # The job runs its checks under ./dev, the nix shell; this half runs without nix, on the bun above.
    check="${check#./dev }"
    if ! bash -c "$check"; then
      ran=1
    fi
  done < <(list_generated_code_checks)
  return $ran
}

status=0
case "$HALF" in
  script-tests | all) run_script_tests || status=1 ;;
esac
case "$HALF" in
  generated-code | all) run_generated_code || status=1 ;;
esac
exit $status
