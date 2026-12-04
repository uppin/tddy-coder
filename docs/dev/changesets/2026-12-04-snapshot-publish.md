# 2026-12-04 — Green master publishes the rolling `snapshot` pre-release

**Type:** Feature
**Stack:** #snapshot 3/4 — [PR #1115](https://github.com/uppin/tddy-coder/pull/1115) (branch `feature/snapshot/publish`, based on #1114, followed by #1116)

After every push to `master` whose CI and Web runs both finished green, GitHub carries a
pre-release tagged `snapshot` pointing at that commit — the binaries it ships are the ones master
just built and tested in release.

## What changed

- **The publish decisions live in one tested script.** `scripts/snapshot-release.ts` holds every
  decision the publisher makes as pure exports — the platform table, `REQUIRED_CHECKS` (pinned by
  test against the ruleset JSON in ci.md), `SNAPSHOT_CHECKS`, the asset names (stable, commit-free
  URLs), the `.deb` version (`<crate version>~snapshot.<UTC yyyymmddHHMM>.<sha7>`, so apt orders
  snapshots by build time below the release they precede), `publishDecision` (every refusal: not a
  push, a fork, a non-master ref, a check unfinished or red or missing, a backwards or redundant
  tag move), `sha256sums`, `renderReleaseNotes` and `staleAssets` — plus the CLI the workflow
  calls: `decide` (gathers the commit's check runs, the current `snapshot` tag and ancestorship
  from GitHub, prints the decision as JSON), `deb-version` and `notes`. `snapshot.yml` cannot be
  exercised from a pull request (`workflow_run` is always master's copy), so these tests are what
  review its behaviour.
- **CI packages each platform** (#snapshot 3/4 jobs, release runs only): `Snapshot package
  (<triple>)` downloads `tddy-release-<triple>`, rewrites every binary's ELF interpreter to the
  system loader and drops the `/nix/store` RPATH (`patchelf`), smoke-runs every binary on stock
  `ubuntu:22.04` and `ubuntu:24.04`, measures the glibc floor (the highest `GLIBC_x.y` symbol
  version any shipped binary requires), tars the set with `install`, the two config templates and
  the AppArmor profile, and builds the `.deb` with `scripts/package-deb.sh`. One 1-day artifact per
  platform. These checks are the `SNAPSHOT_CHECKS` the publisher requires beside the ruleset's
  required set — a binary that does not load fails the run and nothing publishes.
- **The `.deb` packaging is one shared script.** `scripts/package-deb.sh` is `publish.sh`'s
  packaging half (staging, control, conffiles, postinst/prerm, `dpkg-deb`), reading the shipped
  binary set from `install`'s `INSTALLED_BINARIES` — publish.sh's two hard-coded lists are gone,
  which closes that row of the shipped-binary-set TODO entry. `publish.sh` keeps its interface,
  its build, the per-package signing and the upload. The three e2e tests that pinned the old
  lists by name (`askpass_helper_shipping`, `clone_helper_shipping`,
  `sandbox_runner_shipping_acceptance`) now pin the packaging site itself: `package-deb.sh`
  derives the set from `INSTALLED_BINARIES`, verifies every binary before staging, installs into
  `/usr/bin`, and `publish.sh` calls it — the helper's name-pin stays on `install`, which the
  suites' sibling tests already carry.
- **The publisher is serialised and idempotent.** `.github/workflows/snapshot.yml` runs on
  `workflow_run` of CI and Web (completed, master) and by dispatch (`dry_run`, default true —
  computes everything and uploads nothing). Concurrency group `snapshot-release`,
  `cancel-in-progress: false`; two triggers queue two runs and the second's decision is a
  deliberate no-op (`snapshot already at <sha>`). It asks `snapshot-release.ts decide` before
  touching anything, downloads both platform artifacts and the Web run's `tddy-web-dist`, writes
  `SHA256SUMS` and the notes (commit, build time, glibc floor, run link, every checksum), then
  edits the release in place and force-moves the tag — never deletes it — uploading with
  `--clobber` and deleting assets the new snapshot no longer produces. Only this job holds
  `contents: write` (+ `actions: read`, `checks: read`); the workflow default is `contents: read`.
- **`flake.nix` gains `patchelf` and `dpkg`**, so the same commands run locally
  (`package-deb.test.ts` needs `dpkg-deb`) and in CI. The nix cache key includes `flake.nix`, so
  CI's nix cache misses once after this lands.

The full behaviour — assets, what is checked, refusals, the dry run — is documented in
[docs/dev/guides/ci.md § Snapshot release](../../dev/guides/ci.md#snapshot-release).

## Known deferred

- macOS is not built or shipped (operator decision, follow-up TODO).
- The Linux desktop app enters the snapshot with #1116, which extends `snapshotAssetNames`,
  `SNAPSHOT_CHECKS` and the publisher's download list — the decision logic needs no edit.
- The dry-run rehearsal and the first real publish are operator-sequenced, after #1114 merges and
  a master release run exists.
