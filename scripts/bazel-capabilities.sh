#!/usr/bin/env bash
# The host capabilities a non-hermetic Bazel test may need, and whether this host has them.
#
#   scripts/bazel-capabilities.sh require <capability>...
#
# Capabilities: host-tools (tmux, ssh, sshd, ssh-keygen, ssh-agent and ssh-add on PATH, and rg on macOS), host-root,
# cgroups, seatbelt (sandbox-exec), qemu (xorriso, ssh-keygen and ssh, and the host's qemu-img on
# macOS only — on Linux Bazel builds the QEMU itself, //bazel:qemu), livekit (docker and curl, for
# the server scripts/bazel-livekit.sh starts or the tests join). `host-root` and `cgroups` are
# properties of the host that no tool on PATH tells, so nothing is checked for them here: their tests
# fail without them, or skip themselves, which `scripts/bazel-acceptance.sh --capabilities` turns
# into a failure.
# Exit 0 when every tool the named capabilities need is there; 1 with one line per missing tool; 2 for
# a capability nobody defined. It uses shell builtins only, so it works with any PATH: the tools are
# looked up on the caller's, which is the PATH `--config=host-tools` gives the tests.
set -euo pipefail

usage() {
  echo "usage: bazel-capabilities.sh require <capability>..." >&2
  exit 2
}

[[ $# -ge 2 && "$1" == require ]] || usage
shift

tools=()
for capability in "$@"; do
  case "$capability" in
    # The `rg` behind `Grep` is Bazel's (//bazel:ripgrep). Only a macOS jail test still runs the host's.
    host-tools)
      tools+=(tmux ssh sshd ssh-keygen ssh-agent ssh-add)
      if [[ "$(uname -s)" == Darwin ]]; then
        tools+=(rg)
      fi
      ;;
    host-root | cgroups) ;;
    seatbelt) tools+=(sandbox-exec) ;;
    # On Linux Bazel builds the QEMU itself (//bazel:qemu, scripts/bazel-qemu.sh), so the host
    # needs only the tools the tests start beside it. On macOS the module has no binaries and the
    # tests start the host's QEMU.
    qemu)
      tools+=(xorriso ssh-keygen ssh)
      if [[ "$(uname -s)" == Darwin ]]; then
        tools+=(qemu-img)
      fi
      ;;
    livekit) tools+=(docker curl) ;;
    *)
      echo "bazel-capabilities: unknown capability '$capability' (expected host-tools, host-root, cgroups, seatbelt, qemu or livekit)" >&2
      exit 2
      ;;
  esac
done

missing=0
for tool in ${tools[@]+"${tools[@]}"}; do
  if ! type -P "$tool" >/dev/null 2>&1; then
    echo "bazel-capabilities: $tool is not on PATH ($PATH)" >&2
    missing=1
  fi
done
exit "$missing"
