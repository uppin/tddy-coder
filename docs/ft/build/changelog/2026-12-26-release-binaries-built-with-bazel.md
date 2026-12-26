# 2026-12-26 — `./release` builds with Bazel

`./release` builds the shipped command-line binaries with Bazel and needs bazelisk (or bazel) rather than nix.
`./release --desktop` still uses the nix shell for the web bundle and the application. The binaries name the system
loader, so they run on a Linux machine that has no nix store.

See [build/bazel.md](../bazel.md).
