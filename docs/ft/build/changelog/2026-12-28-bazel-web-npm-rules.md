# 2026-12-28 — Bazel builds the first web package, npm packages included

`tddy-react-commons` builds, type-checks and tests with Bazel, the first web package to join the Rust crates.
`tddy_web_package` (`bazel/web.bzl`) declares a web package's `:types`, `:code` and `:unit`. The npm packages come
from the public registry by checksum; a host that cannot reach it runs `scripts/bazel-host-registry.sh` once, and
its private registry answers instead, with no fall back. No npm package runs an install script. A new check
`Web tests` runs the same targets on CI, in a workflow of its own on the same GitHub-hosted runners.

The other web packages and the bundles are not on Bazel yet.

See [build/bazel.md](../bazel.md).
