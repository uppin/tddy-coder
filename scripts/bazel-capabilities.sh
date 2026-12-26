#!/usr/bin/env bash
# The host capabilities a non-hermetic Bazel test may need, and whether this host has them.
#
#   scripts/bazel-capabilities.sh require <capability>...
#
# Capabilities: host-tools (tmux, ssh, sshd, ssh-keygen and rg on PATH), host-root, cgroups, seatbelt,
# qemu. Exit 0 when every tool the named capabilities need is there; 1 with one line per missing tool;
# 2 for a capability nobody defined. It uses shell builtins only, so it works with any PATH: the tools
# are looked up on the caller's, which is the PATH `--config=host-tools` gives the tests.
set -euo pipefail

# TODO(capability-tests): implement
echo "bazel-capabilities: not implemented" >&2
exit 70
