# 2026-12-22 — Bazel builds the RPC transport crates and toolcall

`tddy-connectrpc`, `tddy-daemon-extensions`, `tddy-room-client`, `tddy-stdio`, `tddy-tauri-rpc` and
`tddy-toolcall` build under Bazel, with 21 test targets giving the same results as under cargo. Four
integration tests stay on cargo only — one needs `tddy-service`'s generated protobuf code, two need
`tddy-testing-commons`, one starts a fixture binary through `CARGO_BIN_EXE_*` — each named in its crate's
TODO. See [bazel.md](../bazel.md).
