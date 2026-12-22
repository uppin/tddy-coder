# 2026-12-22 — Bazel builds tddy-rpc, with protoc from the Bazel Central Registry

`tddy-rpc` builds under Bazel, including its `build.rs`, which compiles the wire envelope proto with
prost-build. protoc is a prebuilt binary from `toolchains_protoc`, so Bazel needs neither nix nor an
installed protoc. 15 test targets give the same results as under cargo, and none had to be left out.
See [bazel.md](../bazel.md).
