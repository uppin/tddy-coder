# 2026-12-28 — Bazel tests bring their own zsh

**Type:** Bug Fix (test infrastructure)

The Coder back-channel test of `tddy-agent-launch` ran the host's zsh, which nothing declared: a host without
one could not run the test, and CI installed it with apt.

- `MODULE.bazel` pins Debian 13 `zsh-static` 5.9-8+b25 packages for amd64 and arm64, each `testonly`;
  `//bazel:zsh` selects the package of the execution platform. macOS ships zsh as part of the system, so
  there the target is the checked-in `bazel/macos-zsh.sh`, which execs `/bin/zsh`.
- The test reads its zsh from `TDDY_TEST_ZSH`, which the package's Bazel target sets to the pinned binary.
- The flat-dependency guard knows `//bazel:zsh` as a tool, a testonly download that holds no code of this
  repository, like `//bazel:ripgrep`.
- CI no longer installs zsh, and the nix dev shell no longer carries it: nothing needs a host zsh.
