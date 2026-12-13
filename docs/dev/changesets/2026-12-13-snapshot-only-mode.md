# 2026-12-13 — Snapshot-only worktree mode

**Type:** Feature

`./snapshot-mode on|off|status|build-local` runs a worktree on CI snapshot binaries only, so
frontend-only work never compiles Rust (#snapshot-only 1/3). `on` fetches and `SHA256SUMS`-verifies
the newest green-master snapshot into the per-host cache `~/.cache/tddy/snapshots/<sha>/` — the
same layout the web-only CI shards stage (`docs/dev/guides/ci.md` § Web-only and docs-only PRs), so
the cache dir serves as `TDDY_WORKSPACE_BIN_DIR` and as the daemon's sibling directory without
copying into `target/` — records the SHA in the gitignored `.tddy/snapshot-mode`, and writes the
cargo wrapper `./dev` puts first on PATH inside the shell. While the marker exists, `./dev cargo`,
`./test`, `./release` and `./web-dev --build` refuse with the approved error
(`snapshot-only mode: Rust builds are disabled in this worktree (snapshot <sha>). Run
./snapshot-mode off to build Rust.`), `./web-dev`/`./desktop-dev` skip their cargo build and
resolve the daemon and its siblings from the cache. Where no snapshot can serve the worktree —
darwin, or a stack base whose Rust changes no master snapshot contains — `on` exits 2 asking for
`./snapshot-mode build-local`, which is the operator's explicit call, never automatic, and stages a
local `./release` set into the cache keyed by the commit SHA. Skew: a snapshot newer than the base
warns; proto or generated-code drift fails. No fallback of any kind.

The decisions are pure functions in `scripts/snapshot-mode.ts` (unit-pinned) mirrored by the shell
library (`./snapshot-mode`'s sourced half — the guards `./dev`, `./test`, `./release`, `./web-dev`
and `./desktop-dev` share, and the only copy the generated cargo wrapper sources); the unit suite
cross-checks the two so the approved texts cannot drift. Tests: 15 unit + 10 end-to-end (real
scripts in a temp worktree, fixture snapshot, stub toolchain, no network).

See [docs/dev/guides/ci.md § Snapshot-only worktree mode](../guides/ci.md#snapshot-only-worktree-mode).
