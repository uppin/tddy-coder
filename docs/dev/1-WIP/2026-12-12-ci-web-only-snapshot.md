# Changeset: ci-web-only-snapshot — web-only PRs skip Rust CI, web shards run on snapshot binaries

**Date**: 2026-12-12
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 4 — more than one package/area (CI workflows, a new classifier script, snapshot packaging, web shard staging), a published-artifact contract change, no Rust production code
**Streak:** `#ci-web-only` — n1 of 1 (standalone; see `## Placement`)
PRD: [`2026-12-12-ci-web-only-snapshot-prd.md`](2026-12-12-ci-web-only-snapshot-prd.md)
Discovery: [`2026-12-12-ci-web-only-snapshot-initial-discovery.md`](2026-12-12-ci-web-only-snapshot-initial-discovery.md)
PR: [#1228](https://github.com/uppin/tddy-coder/pull/1228)

## Responsibility

What this PR owns — one vertical slice, independently reviewable and independently mergeable:

- A path classifier, `scripts/ci-web-only.ts`, that maps a PR's changed-file list to exactly one
  mode — `web-only`, `docs-only` or `full` — fail-closed: any path it does not recognise, and an
  empty diff, is `full`. Its CLI mirrors `scripts/web-affected.ts` (`--base/--head` or `--all`)
  and prints `mode=<value>` for `$GITHUB_OUTPUT`.
- The build gate (`build-gate.yml`) exposing that mode beside `build`/`profile`, computed only
  for `pull_request` runs; pushes and dispatches always report `full`.
- `ci.yml` skipping every Rust job when the mode is `web-only` or `docs-only`, aggregators
  (`Rust tests`, `Rust e2e tests`) included, while `Generated code` keeps running; `vm-tests.yml`
  skipping its suites on those modes (its chain leg waits on a `Rust build` artifact that will
  never exist).
- `web.yml` staging the Rust binaries a shard execs from the rolling `snapshot` release on
  `web-only` runs — download, checksum-verify against the release's `SHA256SUMS`, unpack into
  `TDDY_WORKSPACE_BIN_DIR` with the `examples/echo_server` layout the consumers resolve — and
  failing the shard, naming the snapshot, when it cannot. On `docs-only` runs `Web build`, the
  `Web tests` shards and `Storybook build` are skipped; `Web lint` still runs.
- The snapshot tarball gaining `examples/echo_server`, staged from the same release build that
  stages the shipped set, so the artifact the web side consumes is complete.
- `docs/dev/guides/ci.md` describing the modes, the snapshot consumption, the version-skew rule
  and what a skipped Rust check means when reading a web-only PR.

## Boundaries

- No Rust production code, no proto, no `Cargo.*`, no package `src/` changes. This PR's own diff
  touches CI machinery, so it classifies `full` and runs the complete CI it runs today.
- No change to the required-check ruleset, no new required check, no `#automerge`/`#forcemerge`
  change. Skipped Rust checks count as satisfied by GitHub's existing rule; that is the
  operator's accepted trade, recorded in the PRD.
- No fallback: a missing or incomplete snapshot fails the web shard. Never reintroduce a
  `cargo build` fallback for `tddy-coder`/`echo_server` on the web-only path.
- Master pushes, dispatches and non-web PRs keep today's job selection, profiles, caches and
  snapshot publication exactly. The classifier must not be consulted there.
- `scripts/web-affected.ts`'s affected-package logic is reused (workspace dirs), not duplicated
  or changed; the inverse gap in
  [`2026-11-07-web-checks-ignore-the-rust-binaries-they-exec.md`](../todo/2026-11-07-web-checks-ignore-the-rust-binaries-they-exec.md)
  stays open (see `## Prerequisites`).
- Arm64: `Rust build (arm64)` is skipped on web-only/docs-only PRs like every Rust job. It is
  not a required check; arm64 coverage remains on master and on full PRs. Snapshots already
  publish an aarch64 tarball, but PR web shards run x86_64 and consume only that asset.

## Placement

**Streak:** `#ci-web-only` — n1 of 1
**Unit:** standalone
**Base:** `master`
**Branch:** `plan/ci-web-only-snapshot` (assigned to this session by the orchestrator and linked
to work item n114; kept as the PR head instead of cutting a `feature/…` branch, so the queue's
branch link stays true)
**Why standalone:** the classifier, the gate output, the job guards and the snapshot staging are
one vertical slice — each part is meaningless to merge without the others (a classifier nothing
reads is dead code; a guard reading a mode nothing computes is a layer split). One PR, no
`gh stack` registration.

## Dependencies

None. This PR consumes only what `master` already ships: the rolling `snapshot` release
(`.github/workflows/snapshot.yml`), `scripts/web-affected.ts`'s workspace reading, and the
`build-gate.yml` outputs pattern. Nothing here implements a surface another PR owns.

## Draft PR contract

The first push of this PR (commit 2, before any green step) publishes the testable contract:

- `scripts/ci-web-only.ts` with the exported classifier signature
  (`classifyChangedFiles(changedFiles, workspace): "web-only" | "docs-only" | "full"`, plus the
  CLI), its body not yet implementing the allowlist — enough for imports and the CLI shape to
  exist, never a merge candidate.
- `scripts/ci-web-only.test.ts`: failing unit tests pinning the classification (AC1–AC3, AC2's
  fail-closed cases).
- `scripts/ci-web-only-ci.test.ts`: failing workflow-shape tests pinning the gate output, the
  Rust-job guards, `Generated code` unguarded, the snapshot staging step in `web.yml`, the
  `docs-only` skips and `echo_server` in the snapshot staging (AC1, AC3–AC5).
- This changeset's acceptance tests (below) are presented to the operator for review at that
  point (step 6e) before any green step starts.

## Green wave

**Wave:** 1 of 1
**Greenable independently:** yes — every failing test is a unit or workflow-shape test over this
node's own files; no other PR's behaviour is exercised.
**Concurrent with:** nothing (single-node streak)
**Blocks:** nothing

## Prerequisites

| Record | Verdict | Action |
|---|---|---|
| [`2026-11-07-web-checks-ignore-the-rust-binaries-they-exec.md`](../todo/2026-11-07-web-checks-ignore-the-rust-binaries-they-exec.md) | ⚠ During — the inverse trigger gap (Rust-only changes run neither web suite) | Do not claim or close it. This node's classifier forces full CI on any Rust path, which incidentally runs those suites; the per-package extra-inputs fix it proposes stays future work. Re-check at wrap that the classification did not shrink web coverage on Rust diffs. |
| [`2026-11-07-desktop-check-does-not-follow-the-tddy-web-bundle.md`](../todo/2026-11-07-desktop-check-does-not-follow-the-tddy-web-bundle.md) | — Unrelated | The desktop check runs no tests; `packages/tddy-desktop` is a JS workspace dir, so its changes classify web-only, which changes nothing it executes. Not recorded in scope. |

No `packages/*/docs/code-issues/` record names CI or `scripts/`, and none in this change's path
is claimed by an in-flight PR — no wait-or-proceed fork.

## Scope

- `scripts/ci-web-only.ts` (new) — classifier + CLI, reusing `readWorkspace` from
  `scripts/web-affected.ts`.
- `scripts/ci-web-only.test.ts` (new), `scripts/ci-web-only-ci.test.ts` (new) — the red tests;
  both added to the `Generated code` job's script-test list in `ci.yml`.
- `.github/workflows/build-gate.yml` — `mode` output; full-history checkout/diff only for
  `pull_request` runs.
- `.github/workflows/ci.yml` — mode guard on every Rust job and both aggregators; `echo_server`
  staged into the release set (`examples/echo_server`) on release runs; script-test list gains
  the two new test files. `Generated code` unguarded.
- `.github/workflows/web.yml` — snapshot download/verify/stage step replacing the two
  `cargo build` steps when the mode is `web-only` (cargo steps remain for `full` runs, i.e.
  master); shards and `Web build` skipped when `docs-only`.
- `.github/workflows/storybook.yml`, `.github/workflows/vm-tests.yml` — mode guard (`Storybook
  build` also skips on `docs-only`; VM suites skip on both fast modes).
- `scripts/snapshot-release.ts` only if the asset contract needs the example named — default no:
  the tarball name and asset list do not change, only its contents grow by one file.
- `docs/dev/guides/ci.md` — the modes, snapshot consumption, skew rule, skipped-check reading.

**The allowlist (State B, fail-closed).** A changed path is web-only when it sits under a JS
workspace package directory (the root `package.json` `workspaces` list, read — never restated),
or is one of: root `package.json`, `bun.lock`, `bunfig.toml`,
`.github/workflows/web.yml`, `.github/workflows/storybook.yml`, `scripts/web-affected.ts`,
`scripts/web-ci.ts`, `scripts/web-package-boundary.ts`, `scripts/vite-prebundle.ts`, or a
TypeScript/script test the web lint job runs — the exact set is enumerated in the classifier and
pinned file-by-file by its tests. A path is docs when it lies under `docs/` or is a `*.md` file.
Mode is `docs-only` when every path is docs; `web-only` when every path is web-only or docs and
at least one is web-only; otherwise `full`. Anything else — any Rust crate path, any `proto/`,
`Cargo.toml`/`Cargo.lock`, `flake.nix`/`flake.lock`, `.github/workflows/ci.yml`,
`build-gate.yml`, `snapshot.yml`, `scripts/ci-*`, `scripts/snapshot-*`, `install`, an unknown
top-level path, or an empty diff — is `full`.

**Version skew, stated plainly.** A web-only PR tests its TypeScript against master binaries that
may be newer than its base. That is safe by construction of the allowlist: a web PR cannot change
a proto, a Rust RPC or the generated contract a binary serves (all force `full`), so the only
skew left is a snapshot newer than the PR's expectations — the same direction master itself tests
after merge. The rolling release is the operator's choice; no base-pinned snapshot is fetched.

## Acceptance tests

| # | Test | Where | Verifies |
|---|---|---|---|
| AC1 | `classifies a diff touching only web workspace packages as web-only` (+ dependent-package and web-script cases) | `scripts/ci-web-only.test.ts` | web-only mode |
| AC2 | `a Rust, proto, Cargo, flake, ci-workflow or unknown path forces full` (one test per trigger family, plus empty diff) | `scripts/ci-web-only.test.ts` | fail-closed |
| AC3 | `a diff of only docs and markdown is docs-only; docs plus web is web-only` | `scripts/ci-web-only.test.ts` | docs-only fast path |
| AC4 | `web.yml stages tddy-coder and echo_server from the snapshot on web-only runs and keeps the cargo build only for full runs` | `scripts/ci-web-only-ci.test.ts` | snapshot consumption, no fallback on the fast path |
| AC5 | `every Rust job in ci.yml is guarded by the mode and Generated code is not; the snapshot staging includes examples/echo_server` | `scripts/ci-web-only-ci.test.ts` | Rust skip + tarball completeness |
| AC6 | `push and dispatch runs report mode full` (gate output contract) | `scripts/ci-web-only-ci.test.ts` | master unchanged |

AC4's end-to-end half — a real web-only PR's shard actually execing snapshot binaries — can only
be proven by the first web-only PR after this merges; it is named as a follow-up verification in
the PR body, not claimed from this PR's (full-mode) CI.

## TODO

- [x] Record initial discovery
- [x] Create/update PRD documentation
- [x] Create changeset
- [x] Commit 1 — planning docs on the branch, open draft PR
- [x] Create failing acceptance tests (AC1–AC6)
- [x] Run acceptance tests (verify they fail for the missing implementation)
- [x] USER REVIEW — acceptance tests (operator approved 2026-12-12 in the planning session)
- [x] Green step 1 — implement `scripts/ci-web-only.ts` (classifier + CLI); unit tests pass
- [x] Green step 2 — `build-gate.yml` exposes `mode` (PR diff only; `full` otherwise)
- [x] Green step 3 — guard `ci.yml` Rust jobs + aggregators and `vm-tests.yml`; keep `Generated code`
- [x] Green step 4 — stage `examples/echo_server` into the release set / snapshot tarball
- [x] Green step 5 — `web.yml` snapshot staging on web-only, cargo kept for full, docs-only skips; `storybook.yml` docs-only skip
- [x] Green step 6 — workflow-shape tests green; register both new test files in the `Generated code` job
- [x] Green step 7 — update `docs/dev/guides/ci.md` (modes, skew, skipped-check reading, snapshot contents)
- [x] Scoped verification: `./dev bun test scripts/ci-web-only.test.ts scripts/ci-web-only-ci.test.ts scripts/web-affected.test.ts scripts/web-ci.test.ts scripts/master-release-ci.test.ts scripts/snapshot-workflow.test.ts`; no cargo gate (no Rust touched)
  - Run as the full `Generated code` script-test list (21 files, 216 tests, 0 fail) — a superset of the scoped list above; actionlint is not available in `./dev`, so the five touched workflows were validated by `Bun.YAML.parse` instead.
- [ ] Wrap docs and ready the PR (`/pr-wrap`; CI then proves the full-mode path unchanged)
