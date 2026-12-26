# 2026-12-26 — Bazel for the Rust crates, streak 3 (9/12): `tddy-daemon`

**Type:** Feature (build infrastructure)
**PR:** [#1347](https://github.com/uppin/tddy-coder/pull/1347) · **Branch:** `feature/bazel-rust-3/daemon`

- **`tddy-daemon` on Bazel:** its library, `bin-tddy-daemon`, unit target and 41 integration suites run hermetically,
  with no host tool. Its seven LiveKit-container suites stay with cargo.
- **Tests:** the crate's stand-in scripts are written without a write fd that a sibling test's fork could inherit
  (an `ETXTBSY` race that 20 parallel runs exposed).
- **Docs:** [`docs/ft/build/bazel.md`](../bazel.md) and lesson 78 in `.agents/skills/migration-to-bazel/SKILL.md`.
