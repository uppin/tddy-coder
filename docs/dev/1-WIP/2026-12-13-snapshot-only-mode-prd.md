# PRD: Snapshot-only worktree mode (#snapshot-only 1/3)

**Date**: 2026-12-13
**Type**: Feature
**Streak:** `#snapshot-only` — n1 of 3

## Summary

A worktree can be switched to CI snapshot binaries only, so frontend-only work never builds Rust.
`./snapshot-mode on` fetches the newest green-master snapshot into a per-host cache, records its SHA
in the worktree, and points every launcher and test at it. Any Rust build in that worktree then fails
with an informative error instead of compiling.

## Background

CI already proves this shape: web-only PRs skip Rust and run the web side on snapshot binaries
(PR #1228, `docs/dev/guides/ci.md` § Web-only and docs-only PRs). Locally there is no equivalent, so a
frontend-only agent still pays full Rust builds through `./web-dev --build`, `./test` and `./dev`.

## Operator decisions (2026-12-13, all option A)

- Q1: gitignored `.tddy/snapshot-mode` (holds the snapshot SHA), toggled by `./snapshot-mode on|off`.
- Q2: per-host cache `~/.cache/tddy/snapshots/<sha>/`, newest green-master snapshot, `SHA256SUMS`
  verified, explicit refresh only. Snapshot newer than base warns; proto/gen drift fails.
- Q3: export `TDDY_WORKSPACE_BIN_DIR=<cache>`; `./web-dev`, `./desktop-dev` and the `./test` web path
  use it. No copying into `target/`.
- Q4 (revised): on macOS, ask the operator whether to trigger `./snapshot-mode build-local` (a `./release` of the snapshot set staged into the per-host cache keyed by the commit SHA, then used exactly like a CI snapshot). Declined means not switched on, with the reason printed. No silent fallback.
- Q5: script guard in `./dev`, `./test`, `./release`, `./web-dev --build`, plus a cargo wrapper on
  `PATH` inside the `./dev` shell. Error: `snapshot-only mode: Rust builds are disabled in this
  worktree (snapshot <sha>). Run ./snapshot-mode off to build Rust.`
- Q6: planner marks the node; implementer switches on. Needing Rust means stop, report, operator
  approves `off`, node reclassified `full`. No automatic fallback.

## Acceptance criteria

- [ ] `./snapshot-mode on` on Linux x86_64/aarch64 records the verified snapshot SHA per worktree.
- [ ] On macOS with an empty cache, `./snapshot-mode on` stops and asks for a local release build; a populated local cache switches on like a CI snapshot.
- [ ] In snapshot mode, `./dev cargo build`, `./test`, `./release` and `./web-dev --build` fail with
  the approved error text and build nothing.
- [ ] In snapshot mode, web work runs against the snapshot binaries via `TDDY_WORKSPACE_BIN_DIR`.
- [ ] `./snapshot-mode off` restores normal builds with no residue in `target/`.
- [ ] A normal worktree (no marker) is byte-for-byte unaffected.
