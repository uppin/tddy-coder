# 2026-12-25 — Bazel for the Rust crates, streak 3 (7/12): `tddy-daemon-rpc`

**Type:** Feature (build infrastructure)
**PR:** [#1345](https://github.com/uppin/tddy-coder/pull/1345) · **Branch:** `feature/bazel-rust-3/daemon-rpc`

- **`tddy-daemon-rpc` on Bazel:** its library, unit target and 138 of its 144 integration suites run hermetically. Three
  suites that run the host's OpenSSH tools or ripgrep run with `bazel test --config=host-tools`, and its three macOS
  Seatbelt suites stay with cargo.
- **Flat dependencies:** two `:api` contracts (`tddy-daemon-rpc/api`, `tddy-session-tool-client/api`), a
  `tddy-daemon-rpc/whole/wiring-tests` part for the suites that drive the tool client's implementation, and allowlist
  rows `P147` and `T10` cut.
- **One leaking suite fixed:** `project_home_terminal_keys_acceptance` stops its stand-in jail runner when the test ends.
  It took 300 s under Bazel before; it now takes under a second.
- **Docs:** [`docs/ft/build/bazel.md`](../bazel.md), [`docs/dev/guides/bazel.md`](../../../dev/guides/bazel.md), and
  lesson 77 in `.agents/skills/migration-to-bazel/SKILL.md`.
