# 2026-12-26 — Bazel for the Rust crates, streak 3 (8/12): `tddy-telegram-control`

**Type:** Feature (build infrastructure)
**PR:** [#1346](https://github.com/uppin/tddy-coder/pull/1346) · **Branch:** `feature/bazel-rust-3/telegram-control`

- **`tddy-telegram-control` on Bazel:** its library, unit target and all 26 integration suites run hermetically, with
  no host tool and no exclusion.
- **Flat dependencies:** two `:api` contracts (`tddy-telegram/api`, `tddy-telegram-control/api`) hold only pure
  traits, value types and constants. The last `waits_for: "#1346"` rows are cleared.
- **Docs:** [`docs/ft/build/bazel.md`](../bazel.md), [`docs/dev/guides/bazel.md`](../../../dev/guides/bazel.md), and
  lesson 76 in `.agents/skills/migration-to-bazel/SKILL.md`.
