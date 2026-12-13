# Changeset: Snapshot-only worktree mode (#snapshot-only 1/3)

**Date**: 2026-12-13
**Status**: 🚧 In Progress
**PR**: [#1231](https://github.com/uppin/tddy-coder/pull/1231)
**Type**: Feature
**Complexity**: 3 — shell/TS scripts across several launchers, a spawned-process seam, no Rust crate change
**Snapshot mode:** full

## Initial Discovery

[2026-12-13-snapshot-only-mode-initial-discovery.md](./2026-12-13-snapshot-only-mode-initial-discovery.md)

## Affected Packages

- **scripts** (repo root): new `snapshot-mode` tooling and its tests; guards in `./dev`, `./test`,
  `./release`, `./web-dev`, `./desktop-dev`. No Rust package changes.

## Related Feature Documentation

- [2026-12-13-snapshot-only-mode-prd.md](./2026-12-13-snapshot-only-mode-prd.md)
- `docs/dev/guides/ci.md` § Snapshot release, § Web-only and docs-only PRs (PR #1228)

## Summary

`./snapshot-mode on|off` switches a worktree to CI snapshot binaries only. On: fetch and verify the
newest green-master snapshot into `~/.cache/tddy/snapshots/<sha>/`, record the SHA in
`.tddy/snapshot-mode`, export `TDDY_WORKSPACE_BIN_DIR=<cache>` from the launchers, and refuse every
Rust build with the approved error. Off: remove the marker and restore normal builds.

## Scope

- [ ] `./snapshot-mode on|off|status` with per-worktree marker `.tddy/snapshot-mode`
- [ ] Per-host snapshot cache with `SHA256SUMS` verification and explicit refresh
- [ ] Launchers (`./web-dev`, `./desktop-dev`, `./test` web path) resolve binaries from the cache
- [ ] Rust-build refusal in `./dev`, `./test`, `./release`, `./web-dev --build` and `cargo` in-shell
- [ ] macOS: no cached snapshot stops and asks for `build-local`; a populated local cache is used like a CI snapshot
- [ ] Skew handling: newer-than-base warns, proto/gen drift fails
- [ ] `./snapshot-mode build-local` (any platform, operator-approved only, never automatic): `./release` the snapshot set into the per-host cache keyed by the commit SHA — for darwin, and for a stack base whose Rust changes no CI snapshot has
- [ ] Docs: `docs/dev/guides/ci.md` gains a local snapshot-mode section at wrap

## Responsibility

This PR owns the whole local mechanism: the `./snapshot-mode` command, `scripts/snapshot-mode.ts`
(marker, target, cache and guard decisions), the cargo wrapper it installs into the `./dev` shell,
and the guard hooks in `./dev`, `./test`, `./release`, `./web-dev` and `./desktop-dev`.

## Boundaries

No Rust code, no CI workflow change, no new CI snapshot asset, no automatic fallback
to building Rust, and no agent/skill guidance (that is n2, which consumes this node's surface).

## Placement

**Streak:** `#snapshot-only` — n1 of 3
**Unit:** stack `snapshot-only` — position 1 of 2 (**n1** · n2), in a 3-node streak with standalone n3
**Base:** `master`
**Why stacked:** root of the only stack; n2 consumes its published surface.

## Dependencies

None — stack root.

## Draft PR contract

Publish `scripts/snapshot-mode.ts` with the owned function signatures plus
`scripts/snapshot-mode.test.ts` failing against them, and the `./snapshot-mode` shell entry naming
the same verbs. The PR then implements them in the same PR; it never merges in this state.

Published surface (signatures only in commit 2):

- `readSnapshotMode(worktreeRoot): { sha: string } | null`
- `snapshotTarget(platform, arch): { triple, asset } | { refuse: string }`
- `snapshotCacheDir(home, sha): string`
- `guardDecision(mode, command): { allow: true } | { allow: false, error: string }`
- `skewVerdict(snapshotSha, baseSha, protoDrift): "ok" | "warn-newer" | "fail-drift"`

CLI seams the end-to-end tests (and only they) use, so no test needs the network:
`./snapshot-mode on --snapshot-dir <dir> --sha <sha>` (verify the dir's `SHA256SUMS`, then cache
it), `TDDY_SNAPSHOT_CACHE_ROOT` (default `~/.cache/tddy/snapshots`),
`TDDY_SNAPSHOT_PLATFORM` / `TDDY_SNAPSHOT_ARCH` (default the host), `TDDY_SNAPSHOT_ANCESTOR_SHA` (the stack-base commit whose diff `on` checks for Rust; production derives it from git). Production `on` with no flags
fetches the newest green-master snapshot and learns its SHA from the release's target commit.
`./snapshot-mode on` also writes the cargo wrapper at `.tddy/snapshot-mode-bin/cargo`; `./dev`
prepends that directory to `PATH` when the marker exists.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — every test is a bun unit test over injected inputs
**Concurrent with:** nothing (stack root)
**Blocks:** n2 (its guidance names this node's script, marker and error text)

## Technical Changes

### State A (Current)

No local snapshot mode. `./web-dev --build`, `./test` and `./dev cargo …` always compile Rust;
web-only CI (PR #1228) is the only snapshot consumer, staging into `TDDY_WORKSPACE_BIN_DIR`.

### State B (Target)

`./snapshot-mode on` verifies and caches the newest green-master snapshot per host, records its SHA
per worktree, launchers export `TDDY_WORKSPACE_BIN_DIR=<cache>`, and every Rust build path refuses
with: `snapshot-only mode: Rust builds are disabled in this worktree (snapshot <sha>). Run
./snapshot-mode off to build Rust.`

### Delta

- `snapshot-mode` (new, repo root) + `scripts/snapshot-mode.ts` + `scripts/snapshot-mode.test.ts`
- `./dev`, `./test`, `./release`, `./web-dev`, `./desktop-dev`: one guard call each, marker-gated

## Implementation Milestones

- [x] M1: marker + target + cache decisions green (`scripts/snapshot-mode.test.ts`)
- [x] M2: `./snapshot-mode on|off|status` fetches, verifies `SHA256SUMS`, records SHA
- [x] M3: launchers export `TDDY_WORKSPACE_BIN_DIR` and skip their cargo builds in snapshot mode
- [x] M4: guards refuse Rust builds with the approved error; cargo wrapper inside `./dev`
- [x] M5: end-to-end check on a frontend-only worktree; `./snapshot-mode off` restores builds
  (the e2e suite: on/off, the four refusals, launcher resolution, the two exit-2 asks)

## Testing Plan

**Primary:** bun unit tests (`scripts/snapshot-mode.test.ts`, `bun:test`, Given/When/Then) over
injected platform, arch, marker text and drift inputs — the same shape as
`scripts/snapshot-release.test.ts`. Shell behaviour is pinned by asserting the guard decision and
error string, not by building Rust. Scoped verification: `./dev bun test scripts/snapshot-mode.test.ts`.

## Acceptance Tests

### scripts

- [ ] `readSnapshotMode` returns the recorded SHA for a marked worktree and null without a marker
- [ ] `snapshotTarget` maps linux x86_64/aarch64 to assets and darwin to the build-local ask
- [ ] `snapshotCacheDir` is per-host and keyed by SHA
- [ ] `guardDecision` refuses cargo build/test and the launcher builds in snapshot mode, with the
  approved error text; allows everything with no marker
- [ ] `skewVerdict` warns when the snapshot is newer than base and fails on proto/gen drift

End-to-end (`scripts/snapshot-mode.e2e.test.ts`, real scripts in a temp worktree, fixture snapshot,
stub toolchain, no network, no sleeps):

- [ ] `on` writes `.tddy/snapshot-mode` with the SHA; `off` removes it
- [ ] With the marker, the `./dev` cargo wrapper, `./test`, `./web-dev --build` and `./release`
  exit non-zero with exactly the approved error; without it the guard path does not refuse
- [ ] A launcher resolves its binaries from `TDDY_WORKSPACE_BIN_DIR` (the fixture set), not `target/`
- [ ] On linux with Rust changes on the stack base, `on` exits 2 asking for `build-local` from the parent SHA, no marker
- [ ] On darwin with an empty cache, `on` exits 2 with exactly `snapshot-only mode: no CI snapshot is published for darwin. Run ./snapshot-mode build-local to build the snapshot set with ./release into the local cache, or decline to stay in full mode.` and writes no marker; with a populated local cache it switches on

## Decisions & Trade-offs

- All Q1–Q6 decisions are the operator's (2026-12-13, option A each); see the PRD. No fallback of
  any kind: a missing or drifted snapshot fails, it never builds Rust instead.
- `/snapshot-mode on --snapshot-dir … --sha …` is the staging seam the e2e tests use; in
  production it is also how a `build-local` result is switched on (the command prints the exact
  invocation). No-flags `on` on darwin uses the newest local cache entry; an empty cache exits 2
  with the ask.
- The cargo wrapper's PATH prepend happens *inside* the `./dev` shell
  (`nix develop -c bash -c 'export PATH=…'`): `nix develop -c` fronts the dev shell's own PATH,
  so a prepend done outside it would be buried and the wrapper would never shadow cargo.
- `./test` refuses wholesale in snapshot mode (it builds Rust before anything runs); the web
  test path in snapshot mode is `./dev bun test …`.
- `desktop-dev` in snapshot mode skips its sibling cargo build and exports
  `TDDY_WORKSPACE_BIN_DIR` (the hosted daemon and fixtures read it); `tauri dev`'s own build of
  tddy-desktop is outside the approved guard list (§ Scope) and is not refused here.
- The approved e2e launcher-resolution assertion needs the files every real worktree carries;
  the red-phase fixture symlinked only the scripts, so the fixture was completed (dev.daemon.yaml,
  the LiveKit image reference, a 200-always curl stub for the readiness probes). Assertions and
  expectations are unchanged — the launcher now runs its real startup path in the test.
- The approved error/ask texts exist in two worlds by design — the TS module (unit-pinned) and
  the shell library (e2e-pinned, and the only copy the generated cargo wrapper sources). Three
  unit tests cross-check the two so they cannot drift apart.

## TODO

- [x] Record initial discovery (`2026-12-13-snapshot-only-mode-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b — nothing relevant)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved as revised-4, 22 tests)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./dev bun test scripts/snapshot-mode.test.ts`) — verify pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo fmt --check` unaffected; shell/TS lint per scripts)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
