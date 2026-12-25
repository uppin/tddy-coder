# 2026-12-25 — Flat dependencies: 22 unused dependency edges cut (`#flat-deps` 3/15)

**Type:** Refactor

Standalone off `master`. No behaviour change; [`flat-dependencies.md`](../guides/flat-dependencies.md) § Allowlist.

- **Rows deleted** from `tools/flat-dependencies/allowlist.json` and `guard_test.py` `MAY_STAY` (661 → 639; `P` 592 → 582, `T` 69 → 57): `P569` `P100` `P348` `P565` `P229` `P71` `P72` `P73` `P74` `P75` `T2` `T3` `T16` `T17` `T19` `T20` `T36` `T46` `T56` `T59` `T60` `T61`.
- **Unused dependencies deleted** from `BUILD.bazel`, `Cargo.toml` and `Cargo.lock`: `tddy-coder` → the five `tddy-build-*` plugin crates and `tddy-changeset`; `tddy-tools` → `tddy-sandbox`, `tddy-changeset`; `tddy-livekit` → `tddy-core`, `tddy-workflow-recipes`; `tddy-daemon-auth` and `tddy-telegram` → `tddy-core`; `tddy-sandbox-runner` → `tddy-agent-backend`; `tddy-agent-backend` → `tddy-sandbox`; `tddy-session-worktree` → `tddy-remote-shell`; `tddy-work-queue` → `tddy-fs`.
- **Tests that only read a sibling's files** (`tddy-core` and `tddy-github` shape tests) take them from `//:workspace-cargo-files`, which is not a dependency edge.
- **Kept as live edges:** `P200` (`tddy-codegen`'s generated adapter in `tddy-index-daemon` calls `tddy_service::to_tonic_status`), `T39` and `T74` (tests parse `tddy-coding-agent-specs/specs/*.yaml`). A grep for a crate's identifier finds neither generated code nor files read as test data.
