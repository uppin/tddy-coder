# Changeset: The snapshot carries the Linux desktop app (#snapshot 4/4)

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — a first-ever Linux Tauri bundle build in CI on two architectures, outside the nix shell (apt webview stack), extends the publisher's checks and assets
**Work item**: n37
**Stack**: #snapshot 4/4 — branch `feature/snapshot/desktop-linux`, base `feature/snapshot/publish`

## Initial Discovery

[2026-12-04-snapshot-desktop-linux-initial-discovery.md](./2026-12-04-snapshot-desktop-linux-initial-discovery.md)

## Prerequisites

### ℹ ANSWERED (partly) — Linux is entirely unverified — [`2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md`](../todo/2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md)

`tddy-desktop` is a workspace member, so CI's `cargo build --workspace` already compiles it on
Linux x86_64 and arm64 — "cargo build --workspace and CI on Linux" is answered. This node verifies
the `deb`/`appimage` bundle targets. Still owed after it: running the Linux app (window, webview,
IPC). Narrow the entry's bullet at wrap; do not delete it.

## Responsibility

On release runs, CI builds the Linux desktop app with `tauri build` for x86_64 and arm64 —
`deb` and `AppImage` bundles — as `Snapshot desktop (<triple>)` checks, and the snapshot publisher
requires those checks and publishes `tddy-desktop-snapshot-<debArch>.deb` and
`tddy-desktop-snapshot-<arch>.AppImage` alongside node 3's assets, covered by `SHA256SUMS`.

## Boundaries

- **No macOS** desktop build (`.app`/`.dmg`) — follow-up.
- **No change to the desktop app's code**, its Tauri config targets, or `./release`.
- **No change to node 3's decision rules** beyond adding the desktop checks and assets.

## Dependencies

| Parent node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #snapshot 3/4 `feature/snapshot/publish` | `scripts/snapshot-release.ts` (`PLATFORMS`, extendable `SNAPSHOT_CHECKS`, `publishDecision`, `staleAssets`, `sha256sums`), `snapshot.yml`, the web dist artifact `tddy-web-dist` | adds `DESKTOP_CHECKS` to `SNAPSHOT_CHECKS`, adds `desktopAssetNames`, makes the publisher download and upload the desktop artifacts | change the decision rules, the CLI assets, or the tag/release mechanics |
| #snapshot 2/4 `feature/snapshot/master-release-ci` | `needs.gate.outputs.profile` | desktop jobs run only on release runs | touch the release build or caches |

## Draft PR contract

1. In `scripts/snapshot-release.ts` (bodies throw "not implemented"):

   ```ts
   /** One `Snapshot desktop (<triple>)` per platform; also appended to SNAPSHOT_CHECKS. */
   export const DESKTOP_CHECKS: string[];
   /** Per platform `tddy-desktop-snapshot-<debArch>.deb` and `tddy-desktop-snapshot-<arch>.AppImage`
    *  (`<arch>` = the triple's first component, AppImage's own naming). */
   export function desktopAssetNames(platforms: Platform[]): string[];
   ```

2. **Failing tests**: `scripts/snapshot-desktop.test.ts` (names, checks, decision, workflow
   structure), listed in "CI script tests".

## Green wave

**Wave:** 3 of 3
**Greenable independently:** the script half, yes; the bundle jobs only run on master after nodes 2–3 merge.
**Concurrent with:** none.
**Blocks:** none.

    n1 → n2 → n3 → n4

```mermaid
graph TD
  WD["tddy-web-dist (web.yml, release runs)"] --> D1["Snapshot desktop (x86_64-unknown-linux-gnu)\ntauri build --bundles deb,appimage"]
  WD --> D2["Snapshot desktop (aarch64-unknown-linux-gnu)"]
  D1 --> A["tddy-desktop-snapshot-&lt;triple&gt; (1 day)"]
  D2 --> A
  A --> S["snapshot.yml: requires DESKTOP_CHECKS · uploads desktopAssetNames"]
```

Must-not edges:

- [ ] The desktop jobs never run on PRs (release runs only).
- [ ] `publishDecision` is not edited beyond reading the extended `SNAPSHOT_CHECKS`.

## Build environment — decided: A (operator, 2026-12-04)

The CLI binaries are portable after patchelf because they link little beyond glibc. The desktop app
links WebKitGTK/GTK. Built in the nix dev shell it links **nix's** WebKitGTK:

| Option | Consequence |
|---|---|
| **A. Build outside nix on `ubuntu-22.04` / `ubuntu-22.04-arm` with apt's `libwebkit2gtk-4.1-dev`** (recommended — Tauri's documented CI path) | `.deb` depends on the distro's `libwebkit2gtk-4.1-0`; AppImage bundles a coherent Ubuntu 22.04 stack; glibc floor 2.35. Cost: a second toolchain setup (rustup pinned to the dev shell's rustc version, bun) for this one job. |
| B. Build in nix, patchelf | `.deb` would load the host's WebKitGTK against a binary built for nix's — ABI drift risk; AppImage bundles nix-store libs with the host glibc. |
| C. Ship AppImage only, built in nix with every nix lib bundled | Large; still a glibc mismatch risk. |

## Affected Packages

None (no crate changes). Repository: `.github/workflows/{ci,snapshot}.yml`,
`scripts/snapshot-release.ts`, `docs/dev/guides/ci.md` (§ Snapshot release),
`docs/ft/desktop/tddy-desktop-tauri.md` (Linux bundles shipped — at wrap).

## Related Feature Documentation

- PRD: `docs/ft/build/1-WIP/PRD-2026-12-04-master-snapshot-release.md` — **wrapped by this node**.
- [tddy-desktop-tauri.md](../../ft/desktop/tddy-desktop-tauri.md).

## Summary

The first Linux desktop bundles anyone can download, built from the same green master commit as the
rest of the snapshot.

## Background

Operator chose to include the Tauri desktop bundle (2026-12-04). Its Linux bundle targets have never
been built (TODO above), which is why it is its own node at the tail.

## Scope

- [x] Settle the build-environment decision — A: apt on ubuntu-22.04(-arm).
- [ ] `ci.yml`: `Snapshot desktop (<triple>)` per platform on release runs — fetch `tddy-web-dist`,
      `tauri build --bundles deb,appimage` (AppImage with `APPIMAGE_EXTRACT_AND_RUN=1`), rename to
      the stable names, upload `tddy-desktop-snapshot-<triple>` (1 day).
- [ ] `scripts/snapshot-release.ts`: `DESKTOP_CHECKS` (in `SNAPSHOT_CHECKS`), `desktopAssetNames`.
- [ ] `snapshot.yml`: download + upload the desktop assets; `SHA256SUMS` covers them.
- [ ] `ci.md`; wrap the stack PRD.

## Technical Changes

### State A (Current)

See discovery. No Linux bundle has been built; the snapshot (node 3) has CLI, deb and web assets only.

### State B (Target)

Two more checks in the snapshot gate, four more assets in the release.

### Delta

| File | Change |
|---|---|
| `ci.yml` | 2 desktop jobs (release runs) |
| `snapshot.yml` | desktop artifacts in, desktop assets out |
| `scripts/snapshot-release.ts` | `DESKTOP_CHECKS`, `desktopAssetNames` |

## Implementation Milestones

- [ ] Contract + failing tests pushed
- [x] Build-environment decision recorded
- [ ] Script half green
- [ ] Desktop jobs green on a `workflow_dispatch` of this branch with the profile forced (rehearsal)
- [ ] First snapshot with desktop assets inspected (install the `.deb` on Ubuntu 22.04/24.04, launch)

## Testing Plan

### Testing Strategy

- **Unit** (bun): asset names, checks list, decision refuses without desktop checks.
- **Workflow structure** (bun + `Bun.YAML`): jobs, release-only condition, bundle targets, artifact
  names, publisher downloads them.
- **Live**: the bundles are only proven by building them — the rehearsal dispatch and the first
  master publish (operator-sequenced). Launching the app stays manual (no display on runners).

## Acceptance Tests

`scripts/snapshot-desktop.test.ts`:
- `names a desktop deb and AppImage per platform`
- `desktop asset names never contain the commit`
- `a snapshot needs every platform's desktop check`
- `does not publish while a desktop check is missing`
- `each platform has a desktop job on release runs that builds the deb and AppImage bundles`
- `desktop jobs upload one artifact per platform for one day`
- `the publisher downloads the desktop artifacts`
- `the desktop tests run in the Generated code check`

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **Build environment: option A** (operator, 2026-12-04) — the desktop jobs build outside nix on `ubuntu-22.04` / `ubuntu-22.04-arm` with apt's `libwebkit2gtk-4.1-dev` and its GTK stack, rustc pinned to the dev shell's version, bun for the web bundle. glibc floor 2.35.

- **Own node at the tail**: the bundles have never been built on Linux; a failure here must not hold
  back the CLI snapshot (nodes 1–3 merge and publish without it).
- **Desktop checks join the snapshot gate** once this node lands: a broken desktop bundle then stops
  the whole snapshot. Alternative (publish CLI assets regardless, desktop only when green) rejected
  for now — one coherent commit per snapshot is the contract.

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)

- Red run (2026-12-04): `bun test scripts/snapshot-desktop.test.ts` — 7 fail (functions throw,
  checks empty, desktop jobs absent; the publisher test fails on a missing `snapshot.yml`, which is
  #snapshot 3/4's to create), 1 passes (listed in "CI script tests" by this commit).
### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)
### From @refactor (Completed Refactorings)

## Validation Results

### Change Validation (@validate-changes)
### Test Validation (@validate-tests)
### Production Readiness (@prod-ready)
### Code Quality (@analyze-clean-code)

## TODO

- [x] Record initial discovery (`2026-12-04-snapshot-desktop-linux-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation (stack PRD, node 1)
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved 2026-12-04)
- [x] TDD Red — write failing unit/integration tests (in the contract commit)
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the CI script tests (`./dev bun test ./scripts/<name>.test.ts` per touched script) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
