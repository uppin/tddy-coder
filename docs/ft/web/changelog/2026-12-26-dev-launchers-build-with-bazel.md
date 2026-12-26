# 2026-12-26 — The development launchers build with Bazel

`./web-dev` and `./desktop-dev` build the daemon and its sibling binaries with Bazel and copy them into
`target/debug`. `--build` builds the `dev` set of `bazel/binaries.tsv`. Both work in a shell with no `USER`.

See [local-web-dev.md](../local-web-dev.md).
