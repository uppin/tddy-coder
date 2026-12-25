# Changeset: Bazel for the Rust crates, streak 3 — build tddy-daemon-livekit and tddy-room-testkit

**Date**: 2026-12-25 · **PR**: #1340 · **Stack**: `#bazel-rust-3` 2/10 (gh stack #1349)

## What changed

- `tddy-daemon-livekit` and `tddy-room-testkit` build and test under Bazel (`bazel/acceptance/daemon-livekit.txt`);
  `tddy-room-testkit` is `testonly`.
- New `packages/tddy-daemon-livekit/api` (`:api`): `SessionTokenMinter`, `RemoteSnapshotSource` (re-exported from
  `tddy-daemon-extensions`), `SessionTerminalBridge`, `AdvertisedSigningKey`, `LIVEKIT_INTEGRATION_ID`, `RosterError`.
  `WorktreeSource` and `RoomRoster` stay in the implementation: their signatures name `tddy-daemon-kernel` and `tddy-service`
  types, deep modules an interface may not depend on.
- `livekit_peer_transport` takes its port types from `//packages/tddy-credential-sync/api` (cuts allowlist row `P113`).
- Dead dependencies `tddy-accounts` and `tddy-credentials` removed from the crate and `Cargo.lock` (cuts `P111`, `T7`).
- Re-enabled under Bazel: `tddy-daemon-auth` unit tests and its two integration tests (TODO deleted), and
  `tddy-agent-launch`'s `session_git_identity` (through `//:workspace-cargo-files`).
- `waits_for: "#1340"` cleared from the remaining rows; `tddy-worktree-service` gains the `tddy-daemon-livekit` dev edge.
- Lesson 71 in `.agents/skills/migration-to-bazel/SKILL.md`.

## Decisions

- `SessionTerminalBridge` is written as `async_trait`'s expansion: an `:api` target takes no proc-macro crate.
- `tddy-daemon-auth` omits the `tddy-livekit` dev edge (no test file uses it; no allowlist row permits it).
- `scripts/bazel-acceptance.sh --all` not run locally (host overloaded, operator directive); CI is the full check.
- `//tools/flat-dependencies:guard_test` fails locally on the base (#1357, `3900bd39b`) with 9 problems that predate this PR; this
  PR adds none.
