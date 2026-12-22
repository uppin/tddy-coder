# 2026-12-22 — Bazel runs the tests that start workspace binaries

Twenty-one integration tests in six crates (`tddy-lsp`, `tddy-askpass`, `tddy-workspace-bins`, `tddy-stdio`, `tddy-agent-backend`, `tddy-code-restructuring`) run under Bazel. The binaries
they start (`fake_lsp`, `tddy-askpass`, `stdio-echo-fixture`, `tddy-acp-stub`) are runfiles, named by a new `test_bins` option of `tddy_rust_crate`. A test that gives the child another working
directory resolves the binary's path first, which cargo's absolute path survives unchanged. Cargo, nix, `./test` and CI are unchanged.
