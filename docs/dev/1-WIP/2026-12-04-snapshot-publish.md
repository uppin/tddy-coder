# Changeset: Green master builds publish the rolling `snapshot` pre-release (#snapshot 3/4)

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — new workflow on `workflow_run`, ordering semantics (two workflows race to finish, never move backwards, serialised publishes), write permissions, binary portability fix-ups, `.deb` packaging split out of `publish.sh`
**Work item**: n37
**Stack**: #snapshot 3/4 — branch `feature/snapshot/publish`, base `feature/snapshot/master-release-ci`

## Initial Discovery

[2026-12-04-snapshot-publish-initial-discovery.md](./2026-12-04-snapshot-publish-initial-discovery.md)

## Prerequisites

### ⚠ DURING — The shipped binary set is restated in eight places — [`2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md`](../todo/2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md)

Packaging takes the set node 2 staged; neither the tarball step nor `scripts/package-deb.sh` lists
binaries. `publish.sh`'s own two lists move into `package-deb.sh`, which should read
`INSTALLED_BINARIES` too — if it does, the entry's `publish.sh` row closes (record it there).

### ⚠ DURING — Tauri Linux unverified — [`2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md`](../todo/2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md)

Not this node's: the desktop app is node 4. This node's asset list must be extendable by node 4
without edits to the decision logic (asset names come from one function).

## Responsibility

After a master push whose gate is green, release `snapshot` (a pre-release) points at that commit
and carries: `tddy-snapshot-x86_64-unknown-linux-gnu.tar.gz`,
`tddy-snapshot-aarch64-unknown-linux-gnu.tar.gz`, `tddy-snapshot-amd64.deb`,
`tddy-snapshot-arm64.deb`, `tddy-web-snapshot.tar.gz` and `SHA256SUMS`; its notes give the commit,
the build time, the glibc floor and every checksum. Binaries load on stock Ubuntu 22.04 and 24.04.
It never publishes from a PR, a fork, another ref, a red or incomplete gate, or an older commit
than the current snapshot.

## Boundaries

- **No profile or cache change** — node 2 owns master's release build and the `tddy-release-<triple>`
  artifacts.
- **No desktop app** — node 4 (`feature/snapshot/desktop-linux`).
- **No macOS**, no signing (`.deb` per-package signing stays a `publish.sh` option).
- **`publish.sh` keeps its interface** (`<repo-path> [--build]`, same env overrides, same upload).
- **No history** of older snapshots, no dated tags.

## Dependencies

| Parent node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #snapshot 2/4 `feature/snapshot/master-release-ci` | `needs.gate.outputs.profile`; artifacts `tddy-release-x86_64-unknown-linux-gnu`, `tddy-release-aarch64-unknown-linux-gnu` (staged set, 0755, 1 day) on release runs; `scripts/stage-release-set.sh` | packaging jobs run only when `profile == 'release'` and download those artifacts | change the profile decision, the release build, the cache feed, or the staged set |
| #snapshot 1/4 `feature/snapshot/test-binaries-by-profile` | nothing this node consumes directly | — | — |

## Draft PR contract

1. **`scripts/snapshot-release.ts`** exporting (bodies throw "not implemented"):

   ```ts
   export type Platform = { triple: string; debArch: string };
   export const PLATFORMS: Platform[];                      // x86_64 → amd64, aarch64 → arm64
   export const REQUIRED_CHECKS: string[];                  // the ruleset's required contexts
   export const SNAPSHOT_CHECKS: string[];                  // "Snapshot package (<triple>)" per platform
   export function snapshotAssetNames(platforms: Platform[]): string[];
   export function debVersion(crateVersion: string, builtAt: Date, sha: string): string;
   export type CheckRun = { name: string; status: string; conclusion: string | null };
   export type PublishInput = {
     event: string; headBranch: string; headRepository: string; repository: string; sha: string;
     checkRuns: CheckRun[]; currentSnapshotSha: string | null; currentIsAncestor: boolean;
   };
   export type PublishDecision = { publish: true } | { publish: false; reason: string };
   export function publishDecision(input: PublishInput): PublishDecision;
   export function sha256sums(files: { name: string; sha256: string }[]): string;
   export function renderReleaseNotes(input: {
     sha: string; builtAt: Date; glibcFloor: string; runUrl: string;
     checksums: { name: string; sha256: string }[];
   }): string;
   export function staleAssets(existing: string[], produced: string[]): string[];
   ```

2. **`scripts/package-deb.sh <release dir> <web dist> <out.deb>`** — `publish.sh`'s packaging half
   (layout, control, conffiles, postinst/prerm, `dpkg-deb`), honouring `PUBLISH_*` overrides.
   Contract body: exits 1 "not implemented".
3. **Failing tests**: `scripts/snapshot-release.test.ts`, `scripts/snapshot-workflow.test.ts`
   (workflow structure via `Bun.YAML`), `scripts/package-deb.test.ts`; listed in "CI script tests".

## Green wave

**Wave:** 2 of 3
**Greenable independently:** yes for the scripts and their tests (pure, or run against temp dirs);
the packaging jobs can only *run* on master after node 2 merges — they consume its artifacts.
**Concurrent with:** #snapshot 2/4.
**Blocks:** #snapshot 4/4 (extends `snapshotAssetNames`, `SNAPSHOT_CHECKS` and the publisher's
download list).

    n1 → n2 → n3 → n4

```mermaid
graph TD
  subgraph ci["ci.yml (release runs)"]
    R1["tddy-release-x86_64…"] --> P1["Snapshot package (x86_64-unknown-linux-gnu)\npatchelf · smoke ubuntu:22.04/24.04 · tarball · package-deb.sh"]
    R2["tddy-release-aarch64…"] --> P2["Snapshot package (aarch64-unknown-linux-gnu)"]
  end
  subgraph web["web.yml (release runs)"]
    WB["Web build → tddy-web-dist"]
  end
  P1 --> S["snapshot.yml (workflow_run: CI, Web · master)"]
  P2 --> S
  WB --> S
  S --> D["snapshot-release.ts publishDecision\n(required + snapshot checks green, push to master,\nnot a fork, not older than current)"]
  D --> G["gh: move tag snapshot · upload --clobber · delete stale · notes · prerelease"]
  PS["publish.sh"] --> PD["scripts/package-deb.sh"]
  P1 --> PD
```

Must-not edges:

- [ ] `snapshot.yml` has no `pull_request`, `pull_request_target` or `push` trigger.
- [ ] Only the publish job has `contents: write`; the workflow default is `contents: read`.
- [ ] No step publishes before `publishDecision` said so; the decision never reads a PR head.
- [ ] No workflow or packaging script lists the shipped binaries.

## Affected Packages

None (no crate changes). Repository: `.github/workflows/{ci,web,snapshot}.yml`,
`scripts/snapshot-release.ts`, `scripts/package-deb.sh`, `publish.sh`, `flake.nix` (`patchelf`),
`docs/dev/guides/ci.md` (§ Snapshot release), new feature doc at wrap (stack PRD).

## Related Feature Documentation

- PRD: `docs/ft/build/1-WIP/PRD-2026-12-04-master-snapshot-release.md` (on `feature/snapshot/test-binaries-by-profile`).

## Summary

Turns master's tested release binaries into a downloadable, checksummed, rolling pre-release.

## Background

Operator decisions (2026-12-04): patchelf + smoke test; Linux x64 + arm64; one tarball per platform
plus web tarball, `.deb` per arch and `SHA256SUMS`; gate = ruleset's required set; edit the release
in place and move the tag; `GITHUB_TOKEN`, `contents: write` on the publish job only; 1-day
intermediate artifacts.

## Scope

- [x] `flake.nix`: `patchelf` and `dpkg` in the dev shell.
- [x] `ci.yml`: `Snapshot package (<triple>)` per platform (release runs): download
      `tddy-release-<triple>`; patchelf interpreter → system loader, drop `/nix/store` RPATH; smoke
      every binary (`--version`/`--help`, exit 0) in `ubuntu:22.04` and `ubuntu:24.04`; record the
      glibc floor (highest `GLIBC_x.y` symbol version required); tarball with the install files;
      `bun install` + `package-deb.sh`; upload `tddy-snapshot-<triple>` (1 day).
- [x] `web.yml` `Web build`: upload `tddy-web-dist` on release runs (1 day).
- [x] `snapshot.yml`: `workflow_run` of `CI` and `Web` (completed, `master`) + `workflow_dispatch`
      (`dry_run`, default true); serialised (`cancel-in-progress: false`); decide → download →
      `SHA256SUMS` → notes → `gh release` (create on first run; move tag; `upload --clobber`;
      delete stale; edit notes; `--prerelease`).
- [x] `scripts/snapshot-release.ts` + CLI entry used by `snapshot.yml`.
- [x] `scripts/package-deb.sh`; `publish.sh` calls it.
- [x] `ci.md` § Snapshot release (how to download, what is checked, how to rehearse with the dry run).

## Technical Changes

### State A (Current)

No release exists; nothing packages CI output; `.deb`s are built and uploaded by hand.

### State B (Target)

See the graph above. Release name and tag `snapshot`, pre-release, target the commit; assets with
stable names (URLs never change); notes rewritten per publish.

### Delta

| File | Change |
|---|---|
| `ci.yml` | 2 packaging jobs (matrix or one per arch) on release runs |
| `web.yml` | `tddy-web-dist` upload on release runs |
| `snapshot.yml` | new |
| `scripts/snapshot-release.ts`, `scripts/package-deb.sh` | new, with tests |
| `publish.sh` | packaging delegated to `package-deb.sh` |
| `flake.nix` | `patchelf` |

## Implementation Milestones

- [ ] Contracts + failing tests pushed
- [ ] `snapshot-release.ts` green
- [ ] `package-deb.sh` green; `publish.sh` delegates
- [ ] Workflows; structure test green
- [ ] Dry-run dispatch of `snapshot.yml` against a master release run (after node 2 merges)
- [ ] First real publish inspected (assets, notes, download + run on a stock Ubuntu)

## Testing Plan

### Testing Strategy

- **Decision logic** (unit, pure): every refusal reason and the publish case, asset names, deb
  version ordering, notes and `SHA256SUMS` format, stale-asset computation, and
  `REQUIRED_CHECKS` pinned against the ruleset JSON in `ci.md`.
- **Packaging script** (bun, executed): `package-deb.sh` on a temp release dir + web dist builds a
  `.deb` whose file list (`dpkg-deb -c`) and control fields are as specified — runs where
  `dpkg-deb` exists (the Linux CI runner; the nix shell provides it if added).
- **Workflow structure** (bun + `Bun.YAML`): the must-not list, triggers, permissions, concurrency,
  packaging jobs' smoke images, artifact names.
- **Live**: `snapshot.yml` dry-run dispatch, then the first master publish — operator-sequenced.

### Testing Options Analysis

| Option | Verdict |
|---|---|
| Test `snapshot.yml` from a PR | impossible — `workflow_run` runs master's copy; covered by the dry run |
| `actionlint` | not now (new dependency); structural tests + dry run |
| Smoke only `--version` | chosen floor: proves the loader, interpreter and every needed shared library resolve; behaviour is what master's release tests proved |

## Acceptance Tests

`scripts/snapshot-release.test.ts`:
- `names one tarball and one deb per platform, the web tarball and the checksums`
- `asset names never contain the commit`
- `the deb version orders snapshots by build time and names the commit`
- `publishes a push to master whose required and packaging checks all succeeded`
- `does not publish a pull request`
- `does not publish from a fork`
- `does not publish another branch`
- `does not publish while a required check is still running`
- `does not publish when a required check failed`
- `does not publish when a packaging check is missing`
- `does not move the snapshot back to an older commit`
- `does not republish the commit it already points at`
- `the required checks are the ruleset's required contexts`
- `checksums are listed one per line as sha256sum prints them`
- `release notes name the commit, the build time, the glibc floor and every checksum`
- `assets the new snapshot no longer produces are deleted`

`scripts/package-deb.test.ts`:
- `packages every staged binary, codex-acp, the web bundle, the config and the unit`
- `writes the snapshot version and architecture into the control file`
- `fails naming a missing input`

`scripts/snapshot-workflow.test.ts`:
- `the publisher runs only after CI or Web completes on master, or by hand`
- `the publisher is serialised and never cancels a publish in flight`
- `only the publish job may write contents`
- `the publish job refuses forks and non-push runs before it does anything`
- `the publish job asks the decision script before touching the release`
- `each platform has a packaging job on release runs that smoke-runs the binaries on Ubuntu 22.04 and 24.04`
- `packaging uploads one artifact per platform for one day`
- `the web build hands its bundle on for release runs`
- `publish.sh builds its deb through the shared packaging script`

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **`dpkg` joins the dev shell** (operator, 2026-12-04): `flake.nix` gains `dpkg` beside `patchelf`, so `package-deb.test.ts` runs the same on macOS and Linux.

- **Packaging in `ci.yml`, publishing in `snapshot.yml`.** Packaging is part of the gate (its
  checks must be green), so it runs in the workflow whose run it belongs to; publishing needs both
  workflows' results and write access, so it runs once both are done.
- **Stable asset names, version inside.** URLs never change; the `.deb` version carries
  `~snapshot.<UTC yyyymmddHHMM>.<sha7>` so apt orders snapshots and sorts them below a real release.
- **Same-SHA re-run is a no-op**, not a republish: both workflows finishing triggers two publisher
  runs; the second must not rewrite what the first did.
- **glibc floor is measured, not promised** — notes state the highest `GLIBC_` version any shipped
  binary needs, and the smoke step proves 22.04 (2.35) and 24.04 (2.39). If nixpkgs-unstable's
  glibc pushes the floor above 2.35, the 22.04 smoke fails and nothing publishes — that is the
  intended signal (the fix would be a build against an older glibc, a separate decision).
- **The smoke requires the binary to load and start, not `--version` to exit 0** (implementation,
  2026-12-04). Two shipped binaries refuse `--version`/`--help` by design: `tddy-askpass` rejects
  any non-askpass prompt and `tddy-git-clone` any non-clone command line, so a strict exit-0 smoke
  would fail on binaries that are exactly right. The smoke instead runs each binary with
  `--version` under a timeout and treats only exit 127 — the loader's "interpreter or library
  missing" — as failure, beside an `ldd` check that every shared library resolves. That is the
  floor the smoke exists to prove (the loader, the interpreter, every library); behaviour is what
  master's release tests already proved.
- **The `.deb`'s web bundle is built inside the packaging job** (implementation, 2026-12-04). The
  Web workflow's bundle is the publisher's separate `tddy-web-snapshot.tar.gz`, and a CI job
  cannot wait on another workflow — downloading its artifact would race Web's finish and fail
  CI whenever CI completes first. The packaging job builds the bundle from the same commit; both
  bundles come from the same source tree, so the only difference between them is build
  nondeterminism.

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)

- Red run (2026-12-04): `bun test scripts/{snapshot-release,snapshot-workflow,package-deb}.test.ts`
  — 28 fail (every function throws "not implemented", `snapshot.yml` and the packaging jobs do
  not exist, `package-deb.sh` exits 1), 1 passes (the tests are already listed in "CI script tests").
- `package-deb.test.ts` needs `dpkg-deb` — operator approved adding `dpkg` to the dev shell (see Decisions).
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

- [x] Record initial discovery (`2026-12-04-snapshot-publish-initial-discovery.md`)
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
