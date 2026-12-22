# 2026-12-22 — Bazel builds the protobuf-codegen roots tddy-service, tddy-supervisor and tddy-build

The three crates whose build scripts run prost and tonic build under Bazel, with their `PROTOC` from the registered toolchain: `tddy-supervisor`
(and its binary), `tddy-build` and `tddy-service` (29 `compile_protos` calls across `#[path]` modules, with its own `OUT_DIR` patch). This
unblocks every crate that waited on them; only `tddy-terminal-rpc` and `tddy-index-daemon` remain behind a codegen script. Most of their
tests run under Bazel (`tddy-build`'s acceptance suites and the supervisor's socket and service-environment tests among them), plus
`tddy-connectrpc`'s acceptance suite that waited on `tddy-service`. `tddy-build`'s manifest discovery now finds a `BUILD.yaml` that is a symlink
to a file. See [bazel.md](../bazel.md).
