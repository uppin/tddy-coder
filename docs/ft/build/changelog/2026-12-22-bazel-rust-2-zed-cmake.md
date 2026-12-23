# 2026-12-22 — Bazel builds the crates behind a hermetic cmake

Five more crates build and test under Bazel: `tddy-zed-extensions`, `tddy-index-daemon`, `tddy-lsp-executor`, `tddy-tools` and `tddy-sandbox-app`, with 73 test targets.
`tree-sitter`'s WASM support compiles `wasmtime-c-api-impl`, whose build script runs `cmake`; the build now gets Kitware's prebuilt cmake from `rules_foreign_cc` (pinned, no host cmake involved) instead of leaving these crates out.
23 of the 27 tests planned out ran unchanged. Four files stay out, each with a TODO naming its cause: two `tddy-index-daemon` suites that apply plans end to end, the seatbelt test of `tddy-sandbox-app`, and `tddy-zed-extensions`' `language_server_acceptance`, whose process aborts about 1 run in 20 under load (a wasmtime macOS trap-handler thread; not diagnosed).
What is left outside Bazel is the 20 crates that reach LiveKit/webrtc or Tauri, ordered in `docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`.
Cargo, nix, `./test` and CI are unchanged.
