# Initial Discovery: Master CI builds and tests release (#snapshot 2/4)

**Changeset**: [2026-12-04-snapshot-master-release-ci.md](./2026-12-04-snapshot-master-release-ci.md)
**Date**: 2026-12-04
**Passes**: 1

## Combined Conclusions

- **The gate decides "build or not", nothing else.** `build-gate.yml` has one output, `build`;
  non-`pull_request` events always build. It runs no checkout and no dev shell (5-minute job).
  Both `ci.yml` and `web.yml` call it as job `gate`, so a second output reaches every job of both.
- **Profile-bearing jobs in `ci.yml`** (all debug today):
  - `rust-build` — `cargo build --workspace --bins --examples --locked`; rust-cache `build`,
    `save-if: master`; uploads `rust-fixture-bins` (10 bins + `examples/echo_server`, stripped) and
    `tddy-dist` (11 bins + install files + nix closure), both 1 day.
  - `rust-build-arm64` — same build on `ubuntu-24.04-arm`, rust-cache `build-arm64`, uploads nothing.
  - `rust-test-build` — `cargo nextest archive $args --locked` of the e2e targets; restores
    `test-shard-1`, never saves.
  - `rust-test-shard` ×3 — installs fixture-bins into `target/debug/`, runs
    `bun scripts/nextest-windowed.ts --batches 2 --shard i/3 -- --profile ci --locked -E …`;
    each shard is the sole writer of `test-shard-i` (master only).
  - `rust-e2e-shard` ×6 — installs fixture-bins into `target/debug/`, runs the archive with
    `--extract-to "$PWD" --workspace-remap "$PWD"`.
  - `rust-livekit-e2e` — `cargo build -p tddy-coder-cli --locked`, then nextest; restores only.
  - `rust-lint` — clippy/fmt; profile-independent, saves `lint` on master.
- **`web.yml` shards** build `tddy-coder` and `examples/echo_server` debug with **no cargo cache
  at all** (no `Swatinem/rust-cache` in `web.yml`), so a release build there costs about what the
  debug one does today.
- **`nextest-windowed.ts`** forwards everything after `--` to `cargo nextest run`, and writes JUnit
  under `target/nextest/<nextest profile>/`; it does not hard-code `target/debug` (the one mention
  is a comment). `--cargo-profile release` and `--no-run` therefore pass straight through.
- **Release-only behaviour in product code** (`debug_assertions`, 3 sites):
  `packages/tddy-session-store/src/output/writer.rs:107` — `default_tddy_data_dir()` is
  `tmp/.tddy` (CWD-relative) in debug and `None` (→ `$HOME/.tddy`) in release. Suites relying on
  the default will read/write the runner's `$HOME/.tddy` under release. The other two are in
  `tddy-desktop` (config source; windows subsystem attribute).
- **Bun 1.3.11 ships `Bun.YAML.parse`**, so a workflow-structure test can parse the YAML rather
  than regex it (`scripts/web-workflows.test.ts` uses regex today).
- **Shipped set**: `install`'s `INSTALLED_BINARIES` (+ `tddy-supervisor` under `--systemd`) is the
  source of truth; `ci.yml`'s "Stage the deployment set" restates it unpinned (TODO
  `2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md`).

## Exploration 1

### Sequence

1. Read `ci.yml:119-200` (`rust-test-build`), `:221-320` (`rust-test-shard`), `:368-470`
   (`rust-e2e-shard`), `:551-635` (`rust-livekit-e2e`), `:685-867` (`rust-build`, `rust-build-arm64`).
2. Read `build-gate.yml` in full (outputs at lines 22–33).
3. `grep -n 'rust-cache\|shared-key' .github/workflows/web.yml` — no hits.
4. `grep -n 'target|debug|deps' scripts/nextest-windowed.ts`.
5. `grep -rn debug_assertions packages --include='*.rs'`; read
   `packages/tddy-session-store/src/output/writer.rs:95-115`.
6. `./dev bun -e 'console.log(Bun.version, typeof Bun.YAML?.parse)'` → `1.3.11 function`.

### Findings

See Combined Conclusions. Pass 1 of the n37 work item (node 1's discovery file) covers the
workflows' triggers, concurrency, caches and the ruleset's required checks.
