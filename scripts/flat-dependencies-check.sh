#!/usr/bin/env bash
# scripts/flat-dependencies-check.sh — enforce the flat-dependency policy via Bazel, outside nix.
#
# Usage:
#   scripts/flat-dependencies-check.sh [--base-allowlist <path>]
#
# Runs `bazel query 'kind("rust_.*|cargo_build_script", //packages/...)' --output=streamed_jsonproto`
# under the same clean, nix-free environment as `scripts/bazel-acceptance.sh`, pipes the queried
# target graph into `tools/flat-dependencies/guard.py`, and also runs `//tools/flat-dependencies:guard_test`.
# Exit 0 only when the guard self-tests pass, every workspace crate is classified, zero unallowlisted
# dependency violations exist, zero stale allowlist entries exist, and all packages meet their line caps.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CLEAN_PATH="/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"

die() {
  echo "flat-dependencies-check: $*" >&2
  exit 1
}

bazel_bin="$(PATH="$CLEAN_PATH" command -v bazel || PATH="$CLEAN_PATH" command -v bazelisk || true)"
[[ -n "$bazel_bin" ]] || die "neither bazel nor bazelisk is on $CLEAN_PATH (see docs/dev/guides/bazel.md)"
case "$(cd "$(dirname "$bazel_bin")" && pwd -P)/$(basename "$bazel_bin")" in
  /nix/*) die "$bazel_bin resolves under /nix; the Bazel check must not depend on nix" ;;
esac

bazel_version="$(tr -d '[:space:]' <"$ROOT/.bazelversion")"
[[ -n "$bazel_version" ]] || die ".bazelversion is empty"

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

echo "flat-dependencies-check: running //tools/flat-dependencies:guard_test"
run_bazel test //tools/flat-dependencies:guard_test

echo "flat-dependencies-check: querying //packages/... target graph"
run_bazel query 'kind("rust_.*|cargo_build_script", //packages/...)' --output=streamed_jsonproto \
  | python3 "$ROOT/tools/flat-dependencies/guard.py" \
      --workspace-root "$ROOT" \
      --crates "$ROOT/tools/flat-dependencies/crates.json" \
      --allowlist "$ROOT/tools/flat-dependencies/allowlist.json" \
      "$@"

echo "flat-dependencies-check: ✓ workspace flat-dependency policy passes"
