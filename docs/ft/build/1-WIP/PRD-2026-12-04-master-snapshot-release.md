# Master snapshot pre-release - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Status**: 🚧 In Progress
**Stack**: #snapshot (4 nodes). This PRD covers the whole stack; it lands with node 1 and is wrapped by node 4 — nodes 1–3 wrap only their own changesets and leave it in place.
**Work item**: n37

## Affected Features

- **Primary Feature**: Snapshot release (new — becomes `docs/ft/build/snapshot-release.md` at wrap) —
  every green master build is downloadable from GitHub as the rolling `snapshot` pre-release.
- **Related Feature**: [Continuous Integration](../../../dev/guides/ci.md) — master stops building
  debug: it builds, tests and ships release binaries; PRs are unchanged.
- **Related Feature**: [`./release`, `./install`, `publish.sh`](../../../../release) — the shipped
  binary set is read from `install`'s `INSTALLED_BINARIES`; `.deb` packaging is separated from its
  upload so CI can build it.
- **Related Feature**: [Tauri desktop](../desktop/tddy-desktop-tauri.md) — its Linux build is
  produced and shipped for the first time.

## Summary

After every master push whose required checks are green, GitHub carries a pre-release tagged
`snapshot` holding what `./release` builds, for Linux x86_64 and Linux arm64, plus the web bundle,
a `.deb` per architecture, the Linux desktop app, and a `SHA256SUMS`. The release notes name the
commit, the build time and every checksum. The previous snapshot's assets are replaced in place.

To make that snapshot mean something, master CI itself switches to release: it builds release
binaries, runs the Rust tests and the web tests against them, and only then publishes. PR CI keeps
building debug.

## Background

Nothing is downloadable today. Every host is installed from a checkout with `./release` (a cold
optimised compile of a workspace that links libwebrtc), or from the apt repo `publish.sh` feeds by
hand. CI already compiles the whole workspace on every master push but throws the result away
after a day, in debug, linked against `/nix/store` paths that exist only on the runner.

And no test ever runs a release binary: CI builds debug, the VM chain leg installs debug
(`ci.md` § "Debug binaries, deliberately" names exactly this gap — "a release-only failure … would
go unseen. The place for that is a release-artifact smoke test at publish time").

## Proposed Changes

### What's Changing

1. **Test binaries are found by profile, not by a hard-coded `target/debug`.** Every test that
   execs a workspace binary resolves it through one helper (Rust) or one function (TS) that
   answers `target/<profile>/<bin>` for the profile the test itself was built in, with an
   environment override CI can point anywhere. Suites run identically in debug and release.
2. **Master CI is release-only.** On a push to master:
   - `Rust build` and `Rust build (arm64)` compile `./release`'s package list with `--release`,
     cold — no cargo cache restored or saved for release; only the final binaries leave the job.
   - `Rust tests` and `Rust e2e tests` run their suites with `--cargo-profile release`; the fixture
     binaries they exec are the release builds.
   - The web shards' `tddy-coder` and `echo_server` are release builds.
   - A separate, check-less **cache-feed** job still compiles the debug workspace and test targets
     purely to save the caches PRs restore.
   - PR runs are unchanged: debug, cached.
3. **Release binaries are made portable and smoke-tested.** Each binary's ELF interpreter is
   patched to the system loader and its `/nix/store` RPATH removed; a smoke step runs every binary
   in stock `ubuntu:22.04` and `ubuntu:24.04` containers. A binary that does not load fails the
   run and nothing is published.
4. **Packaging.** Per architecture: `tddy-snapshot-<triple>.tar.gz` (every binary of
   `INSTALLED_BINARIES` + `tddy-supervisor`, plus `install`, `daemon.yaml.production`,
   `supervisor.yaml.production`, `apparmor-tddy-daemon`), `tddy-snapshot-<deb arch>.deb`
   (`publish.sh`'s layout, built by a packaging script `publish.sh` now calls; package version
   `<crate version>~snapshot.<UTC yyyymmddHHMM>.<sha7>` inside, so apt orders snapshots), and the
   Linux desktop app. Asset file names never contain the commit, so
   `/releases/download/snapshot/<asset>` URLs stay stable. Once: `tddy-web-snapshot.tar.gz` and `SHA256SUMS`.
5. **Publishing.** A publisher runs only for a push to `master` of `uppin/tddy-coder` — never for a
   PR, a fork, a dispatch on another branch — and only when every check of the ruleset's required
   set (`Rust lint`, `Rust build`, `Rust tests`, `Web build`, `Web lint`, `Web tests shard
   1/3..3/3`) plus the new packaging/smoke checks concluded `success` on that SHA. It force-moves
   the `snapshot` tag, uploads assets with the same names (`--clobber`), deletes assets no longer
   produced, rewrites the notes, and marks the release a pre-release. It never moves `snapshot`
   backwards: if the current snapshot's commit is not an ancestor of this one, it does nothing.
   Runs are serialised.
6. **Permissions.** Workflows stay `contents: read`; only the publish job gets `contents: write`
   (and `actions: read` to fetch another run's artifacts), using `GITHUB_TOKEN`. No new secret.

### What's Staying the Same

- PR CI: same jobs, debug profile, same caches, same required checks.
- `./release`, `./install` and `publish.sh`'s command lines and behaviour (publish.sh still builds
  and uploads a `.deb`; it delegates the build half).
- Intermediate artifacts keep 1-day retention; only the latest snapshot exists — no history.
- macOS: not built in CI (follow-up TODO).
- The VM test legs (not part of the gate).

## Impact Analysis

### Technical Impact

- 81 Rust test files + 3 TS/JS fixtures switch to the profile-aware lookup (mechanical).
- `ci.yml`, `web.yml`: event-dependent profile; new cache-feed, packaging, smoke jobs;
  `rust-build-arm64` uploads on master.
- New `snapshot.yml` publisher (on `workflow_run` of CI and Web, master only) and a bun script
  `scripts/snapshot-release.ts` holding every decision the workflow makes, tested by
  `scripts/snapshot-release.test.ts`.
- `flake.nix` gains `patchelf` (and, for the desktop node, WebKitGTK inputs already referenced).
- **Cost**: master compiles the workspace and its test targets in release, cold, on each push,
  plus the debug cache feed — roughly two to three times today's master compute. Minutes are free
  (public repo); wall-clock to a snapshot is bounded by the release test compile.
- **Risk**: release-only test failures (timeouts tuned to debug speed are fine; `debug_assertions`
  branches — 3 sites — are not) will surface on master first. That is the point, but it means
  master may go red on merge of a PR that was green in debug.

### User Impact

- Operators can download a tested build: `gh release download snapshot` or the stable URL
  `https://github.com/uppin/tddy-coder/releases/download/snapshot/<asset>`.
- Release notes state the glibc floor proven by the smoke step.

## Implementation Plan

A linear stack of four PRs, each independently reviewable and mergeable:

1. **Profile-aware workspace binaries in tests** — the helper, the sweep, and a pin that no test
   resolves `target/debug/<workspace bin>` by literal path. No CI change.
2. **Master CI builds and tests release** — event-dependent profile in `ci.yml`/`web.yml`, cold
   release build, `--cargo-profile release` test runs, release web fixtures, debug cache feed.
3. **Snapshot packaging and publisher** — portability (patchelf + smoke), tarballs, `.deb` via the
   extracted packaging script, web tarball, `SHA256SUMS`, `snapshot.yml`, the decision script and
   its tests, `ci.md` section.
4. **Linux desktop app in the snapshot** — WebKitGTK in the dev shell for CI, Tauri Linux build
   (binary + `.deb` + AppImage) on master, packaged and published by node 3's publisher.

Verification is CI's: each node's bun script tests and workflow-structure tests run in the
`Generated code` check; node 2 is proven by master's own run; node 3 adds a `workflow_dispatch`
dry-run of the publisher that computes everything and uploads nothing.

## Acceptance Criteria

- [ ] No Rust or TS test resolves a workspace binary through a literal `target/debug/` path; the
      same suites pass in debug and in release.
- [ ] A push to master builds `./release`'s package list with `--release` on x86_64 and arm64, with
      no release cargo cache, and runs `Rust tests`, `Rust e2e tests` and the web shards against
      release binaries.
- [ ] A push to master still saves the debug `build`/`test` caches PRs restore; PR runs are unchanged.
- [ ] Every shipped binary loads in stock `ubuntu:22.04` and `ubuntu:24.04` on its architecture.
- [ ] After a green master push, release `snapshot` (pre-release) points at that commit and carries
      exactly: two platform tarballs, two `.deb`s, `tddy-web-snapshot.tar.gz`, the desktop assets,
      `SHA256SUMS`; notes list SHA, build time and every checksum.
- [ ] The shipped binary list in the snapshot is derived from `install`'s `INSTALLED_BINARIES`.
- [ ] No publish from a PR, a fork, a non-master ref, a red or incomplete gate, or an older commit
      than the current snapshot.
- [ ] Only the publish job holds `contents: write`.

## References

### Affected Features (Complete List)
- Snapshot release (new) — whole feature.
- [ci.md](../../../dev/guides/ci.md) — master profile, cache feed, publisher.
- [tddy-desktop-tauri.md](../desktop/tddy-desktop-tauri.md) — Linux build shipped.

### Related Documentation
- Changesets, one per node, each on its own branch (linked by branch, not path):
  `feature/snapshot/test-binaries-by-profile` (1/4), `feature/snapshot/master-release-ci` (2/4),
  `feature/snapshot/publish` (3/4), `feature/snapshot/desktop-linux` (4/4).
