# Initial discovery — ci-web-only-snapshot (whole work)

## Combined conclusions

- PR CI today (`.github/workflows/ci.yml`, `web.yml`, `storybook.yml`, `vm-tests.yml`, all behind
  `build-gate.yml`): required checks on `master` are `Rust lint`, `Rust build`, `Rust tests`,
  `Web build`, `Web lint`, `Web tests shard 1/3`…`3/3` (`docs/dev/guides/ci.md` § Making the
  checks required). `Generated code`, `Rust e2e tests`, `Rust LiveKit e2e tests`,
  `Rust build (arm64)`, `Storybook build` and the VM checks are not required.
- The only TypeScript-side jobs that compile or exec Rust today are the `Web tests` shards in
  `web.yml`: they `cargo build -p tddy-coder-cli --bin tddy-coder` when a shard's plan has
  `needs-tddy-coder` (`tddy-rust-typescript-tests`, whose `tests/echo-unary.test.ts` spawns
  `$TDDY_WORKSPACE_BIN_DIR/tddy-coder`) and `cargo build -p tddy-livekit --example echo_server`
  when it has `needs-echo-server` (`tddy-livekit-rpc-web`, whose `cypress.config.ts` resolves
  `$TDDY_WORKSPACE_BIN_DIR/examples/echo_server`). Needs are declared per package as
  `tddyCi.needs` and dealt by `scripts/web-ci.ts planShard` / `scripts/web-affected.ts
  affectedPackages`. `Web build`, `Web lint`, `Storybook build` and `Generated code` compile no Rust.
- The master snapshot (`.github/workflows/snapshot.yml`, `docs/dev/guides/ci.md` § Snapshot
  release) is a rolling pre-release `snapshot` pointing at the newest green master commit. Its
  Linux tarball `tddy-snapshot-x86_64-unknown-linux-gnu.tar.gz` is built in ci.yml's
  `Snapshot package (<triple>)` jobs from the release set (`scripts/stage-release-set.sh`:
  `./install`'s `INSTALLED_BINARIES` plus `tddy-supervisor`), patchelf'd to the system loader,
  weak-glibc downgraded, and smoke-run on stock `ubuntu:22.04`/`24.04`. It does **not** contain
  `examples/echo_server` — an example, not an installed binary. Assets carry no commit in their
  names; `SHA256SUMS` is a sibling asset. Snapshots are Linux-only (x86_64 + aarch64).
- Gate mechanics: `build-gate.yml` is a reusable workflow deciding `build` (draft/`#forcebuild`)
  and `profile` (`scripts/ci-profile.sh`: release only on master push/dispatch, else debug).
  Every other job reads `needs.gate.outputs.build` / `.profile`. The aggregator checks
  (`Rust tests`, `Rust e2e tests`) run with `!cancelled()` and fail unless every needed job
  succeeded — a skip plan must skip the aggregators too, or they turn red on skipped shards.
  GitHub counts a skipped required check as satisfied (`ci.md` § Draft PRs); `#automerge` reads
  `gh pr checks --required`.
- `vm-tests.yml`'s chain leg polls for the `tddy-dist` artifact `Rust build` publishes. If
  `Rust build` is skipped, that leg waits in vain — it must be gated on the same classification.
- Operator decisions (2026-12-12, this session): strict fail-closed allowlist **plus** a
  docs-only fast path; rolling `snapshot` release with `echo_server` added to the tarball and a
  hard failure (no cargo-build fallback) when the snapshot is missing; Rust jobs skipped (no new
  required check, no ruleset change) with `Generated code` kept.

## Exploration 1 — workflows and the checks they publish

Files read in full: `docs/dev/guides/ci.md`, `.github/workflows/ci.yml` (job graph via
`grep '^  [a-z-]*:'` plus the `rust-build` and `generated-code` bodies), `web.yml`,
`build-gate.yml`, `storybook.yml`, `snapshot.yml` (head + asset assembly), `vm-tests.yml` (head).

- ci.yml jobs: `gate`, `rust-lint`, `rust-test-build` (e2e archive), `rust-test-shard` ×3,
  `rust-test` (aggregator), `rust-e2e-shard` ×6, `rust-e2e` (aggregator), `rust-livekit-e2e`,
  `rust-compile-timings` (manual dispatch only), `rust-build`, `rust-build-arm64`,
  `snapshot-package` ×2, `snapshot-desktop` ×2 (release runs only), `cache-feed-build` ×2
  (release runs only), `generated-code`.
- `Rust build` stages `rust-fixture-bins` (tests exec these) and `tddy-dist` (VM chain leg) and,
  on release, `tddy-release-<triple>` (what the snapshot packages). The web shards build their
  own `tddy-coder`/`echo_server` today; they do not download `rust-fixture-bins`.
- `scripts/ci-status.sh` reads check runs by name; skipped Rust checks on a web-only PR will read
  as skipped there — the docs update must say so.

## Exploration 2 — which TypeScript jobs need Rust binaries

`grep tddyCi packages/*/package.json`: exactly two packages declare Rust needs —
`tddy-rust-typescript-tests` (`web-bundle`, `tddy-coder`) and `tddy-livekit-rpc-web`
(`echo-server`, `livekit-image`). Spawn sites verified:
`packages/tddy-rust-typescript-tests/tests/echo-unary.test.ts:23-30` (`TDDY_WORKSPACE_BIN_DIR`
?? `target/debug`, joins `tddy-coder`, throws when missing) and
`packages/tddy-livekit-rpc-web/cypress.config.ts:25` (`<binDir>/examples/echo_server`, task
`startEchoServer`). `scripts/web-ci.ts` (`KNOWN_NEEDS`, `planShard`, `planOutputs`) deals unit
suites whole and component specs one-by-one across 3 shards; a shard builds/pulls only what its
own plan needs. `scripts/web-affected.ts` exports `readWorkspace` / `affectedPackages` /
`GLOBAL_INPUTS` — the workspace-dir list a classifier can reuse instead of restating paths.

## Exploration 3 — snapshot contents and portability

`install:1465` `INSTALLED_BINARIES=(tddy-daemon tddy-coder tddy-tools tddy-remote-git-repo
tddy-askpass tddy-session-sync tddy-sandbox-runner tddy-index-daemon tddy-ios-emulator
tddy-git-clone)`; `scripts/stage-release-set.sh` stages those plus `tddy-supervisor` or errors
naming the missing ones. The snapshot tarball adds `install`, the two config templates and the
AppArmor profile, flat. `echo_server` is built by `cargo build --workspace --bins --examples`
in `Rust build` (into `target/<profile>/examples/`) but is staged nowhere except
`rust-fixture-bins/examples/` (debug fixture set, stripped) — the release set has no examples
directory. Portability: snapshot binaries are patchelf'd (system interpreter, no RPATH) and
smoke-proved on Ubuntu 22.04/24.04, so they run on `ubuntu-latest` runners outside the nix
loader paths; web test processes spawn them by path, not through `./dev`.

## Exploration 4 — deferred work in this change's path (Step 2b)

- `docs/dev/todo/2026-11-07-web-checks-ignore-the-rust-binaries-they-exec.md` — ⚠ **During.**
  The inverse gap (a Rust-only change runs neither web suite). This changeset must not claim to
  close it: web-only classification keys off the PR diff, and a Rust change still forces full CI
  here, which incidentally runs those suites. It stays open; recorded in the changeset.
- `docs/dev/todo/2026-11-07-desktop-check-does-not-follow-the-tddy-web-bundle.md` — — unrelated
  (the desktop check runs no tests); not recorded beyond this line.
- No `packages/*/docs/code-issues/` record names CI, the workflows or `scripts/` (those are not a
  package's code); nothing in this change's path is `**Claimed by:**` an in-flight PR, so there
  is no wait-or-proceed fork.
- Active `docs/dev/1-WIP/` changesets touching `ci.yml`/`web.yml`: none found by grep (the three
  hits name CI only in passing).

## Exploration 5 — how CI behaviour is tested here

CI decisions that cannot run from a PR live in unit-tested scripts: `scripts/ci-profile.sh` +
`ci-profile.test.ts`, `scripts/snapshot-release.ts` + test, `scripts/web-affected.ts` +
`web-affected.test.ts`, `scripts/web-ci.ts` + `web-ci.test.ts`. Workflow shape is pinned as data:
`scripts/master-release-ci.test.ts` and `scripts/snapshot-workflow.test.ts` parse workflows with
`Bun.YAML`; `scripts/web-workflows.test.ts` pins check names and gate usage. The `Generated code`
job runs the script-test suite — new tests placed there run on every PR, including web-only ones.
Test style: `bun:test` with Given/When/Then comments (fluent-tests generic guidelines).
