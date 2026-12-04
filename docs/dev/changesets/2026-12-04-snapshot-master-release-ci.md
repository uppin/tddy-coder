# 2026-12-04 — Master CI builds and tests release binaries

**Type:** Feature
**Stack:** #snapshot 2/4 — [PR #1114](https://github.com/uppin/tddy-coder/pull/1114) (branch `feature/snapshot/master-release-ci`, based on #1113, followed by #1115 and #1116)

Master stops building debug for anything it checks. Its build, its tests and the web tests'
backend are release binaries, so a green master means "the release build works", and the binaries
#1115 ships are the ones that were tested.

## What changed

- **The profile is decided once, by the build gate.** `scripts/ci-profile.sh` answers
  `profile=release` for a push to or a manual dispatch on `refs/heads/master`, `profile=debug` for
  everything else (pull requests, `#forcebuild` dispatches on PR branches, other refs); it is
  unit-tested by `scripts/ci-profile.test.ts`. `build-gate.yml` runs it and exposes the answer as a
  second reusable-workflow output, `profile` — also the `target/` subdirectory the profile builds
  into.
- **Every job that compiles Rust reads `needs.gate.outputs.profile`.** On a release run:
  `Rust build` and `Rust build (arm64)` compile `cargo build --release --workspace --bins
  --examples --locked`; the test legs build their targets with `cargo nextest … --cargo-profile
  release`; the fixture binaries they exec are staged from `target/release` (as `tddy-dist` is, so
  the VM chain leg installs release binaries on master); the web shards build their
  `tddy-coder`/`echo_server` fixtures with `--release` and point the suites at them through
  `TDDY_WORKSPACE_BIN_DIR=$PWD/target/release`.
- **A release run keeps no cargo cache** — no restore, no save. Every `Swatinem/rust-cache` step in
  a profile-bearing job is gated to `needs.gate.outputs.profile == 'debug'`; `rust-lint` is
  unchanged (clippy builds no binaries, its `lint` cache stays).
- **The shipped binary set is staged, never restated.** `scripts/stage-release-set.sh <profile-dir>
  <out-dir>` copies exactly what `./install` ships plus `tddy-supervisor` — read from install's
  `INSTALLED_BINARIES` (`INSTALL_SCRIPT` overrides the install script; its own tests,
  `scripts/stage-release-set.test.ts`, run it against stand-in installs), mode `0755`, failing and
  naming every binary the profile directory lacks. `Rust build` uploads the staged set as
  `tddy-release-x86_64-unknown-linux-gnu` and `Rust build (arm64)` as
  `tddy-release-aarch64-unknown-linux-gnu`, both 1-day artifacts — the names #1115's packaging
  downloads.
- **Check-less cache-feed jobs keep PRs' caches warm.** `Cache feed (build)`,
  `Cache feed (build arm64)` and `Cache feed (test shard i/3)` run only on release runs, compile
  the debug work the release jobs replaced (the test feed builds the same windowed slice its shard
  compiles, with `--no-run`), and save the same `build`, `build-arm64` and `test-shard-<i>` keys a
  PR restores. A failure there is visible in the run but blocks nothing — none is a required check.
- **PR runs are unchanged**: debug, cached, same commands; the workflow-structure properties are
  pinned by `scripts/master-release-ci.test.ts` (reads `ci.yml`/`web.yml`/`build-gate.yml` as data
  with `Bun.YAML`), all three run in the `Generated code` check.

The full behaviour — master profile, cache ownership, artifact names — is documented in
[docs/dev/guides/ci.md § Master builds release](../../dev/guides/ci.md#master-builds-release).

## Known deferred

- Suites that break only under release (the `debug_assertions` data-dir default, timing) surface on
  master's own run first — a PR run cannot exercise the release path. The first master release run
  after merge is the detector and is inspected by the operator.
- Packaging, publishing, portability (patchelf, smoke runs, tarballs, `.deb`, `SHA256SUMS`,
  `snapshot.yml`) and the Linux desktop app belong to #1115 and #1116.
