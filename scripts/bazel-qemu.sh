#!/usr/bin/env bash
# The QEMU the VM tests start on this host.
#
#   scripts/bazel-qemu.sh
#
# On Linux it builds //bazel:qemu through scripts/bazel-run.sh and prints the absolute path of the
# built installation's bin directory, which holds qemu-img and the qemu-system emulators. The
# //bazel:qemu module has no macOS binaries, so on macOS the script prints nothing and succeeds:
# the tests keep the QEMU of the dev shell they run in (flake.nix's pkgs.qemu).
#
# A failed build, an empty cquery answer, a bin directory that does not exist or one without
# qemu-img is an error — never a silent use of another QEMU.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BAZEL="$ROOT/scripts/bazel-run.sh"

if [[ "$(uname -s)" == Darwin ]]; then
  exit 0
fi

fail() {
  echo "bazel-qemu: $1" >&2
  exit 1
}

"$BAZEL" build //bazel:qemu || fail "building //bazel:qemu failed; see the output above"

exec_root="$("$BAZEL" info execution_root)" || fail "asking Bazel for its execution root failed"
built="$("$BAZEL" cquery --output=files //bazel:qemu)" || fail "asking Bazel for //bazel:qemu's outputs failed"
mapfile -t built_paths <<<"$built"
[[ ${#built_paths[@]} -eq 1 && -n "${built_paths[0]}" ]] ||
  fail "//bazel:qemu does not name one output path, got: $built"

bin_dir="$exec_root/${built_paths[0]}/bin"
[[ -d "$bin_dir" ]] || fail "//bazel:qemu's bin directory does not exist: $bin_dir"
[[ -x "$bin_dir/qemu-img" ]] || fail "//bazel:qemu has no qemu-img in $bin_dir; the tests would not run"

printf '%s\n' "$bin_dir"
