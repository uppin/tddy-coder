# Continuous Integration

CI runs on **GitHub Actions** (`.github/workflows/ci.yml`). The repo is public, so
Actions is free with unlimited minutes on 4-vCPU / 16 GB Linux runners.

Every pull request that is **ready for review** gets six checks, plus the arm64 build described
below. A **draft** PR builds nothing until it is marked ready or someone comments `#forcebuild` —
see [Draft PRs](#draft-prs). The
test checks publish a **test count**, not just a colour, so a red check names the
tests that failed.

| Check | What it runs | Cold-cache time |
|-------|--------------|-----------------|
| `Rust lint` | `cargo fmt --all --check`, then `cargo clippy --workspace --all-targets -- -D warnings` | ~8 min |
| `Rust build` | `scripts/bazel-bins.sh`: the shipped and test-fixture binaries of `bazel/binaries.tsv`, built with Bazel | not yet measured |
| `Rust tests` | `cargo nextest run --profile ci`, minus the e2e set, over the workspace as 3 shards (`Rust tests shard i/3`), each a sliding window of package batches (`scripts/nextest-windowed.ts --shard i/3`); one `Rust tests` check stands for them | |
| `Rust e2e tests` | `cargo nextest run --archive-file … --profile ci`, restricted to the e2e set, run as 6 shards from an archive of just the e2e test targets — tests that need real infrastructure | |
| `Rust LiveKit e2e tests` | `scripts/bazel-livekit.sh`: Bazel builds and runs the 37 `livekit` targets the acceptance lists name — `tddy-livekit-compat-tests`, the testkit's own suite, and the daemon, session-lifecycle and worktree-service suites — against one shared LiveKit server the script starts and stops; one JUnit case per Rust test (`scripts/bazel-junit.ts`) | |
| `Generated code` | `bun install --frozen-lockfile`, the CI script tests, then `scripts/generated-code.sh check` | ~3 min |
| `Web build` | every web workspace package's `build:ci` (`web.yml`); see [Web checks](#web-checks) | |
| `Web lint` | every web package's `typecheck`, minus `scripts/web-lint-exclusions.json`, and the web rule tests | |
| `Web tests shard 1/3`…`3/3` | the affected web packages' `test:ci` and Cypress component specs, dealt across three shards | |
| `Storybook build` | the static Storybook (`storybook.yml`), when a change reaches the package that owns it | |
| `Bazel` | **only when a `#forcebazel` comment asks for it**: every Bazel target, built and tested on Ubuntu 24.04 in 4 shards, and built with `-c opt` (`bazel.yml`); not required — see [Bazel check](#bazel-check) | |

`Rust lint` runs on its own. **`Rust build` runs first, and the Rust test checks
wait on it**, because a number of suites exec a workspace binary by path rather
than linking it, and cargo never builds those as a side effect of running the
tests — they belong to a different package:

| Binary | Exec'd by |
|--------|-----------|
| `target/debug/tddy-sandbox-runner` | `tddy-daemon-sandbox` `sandbox_runner_stdio_acceptance` |
| `target/debug/tddy-acp-stub` | `tddy-integration-tests` `acp_*`, `codex_acp_*` |
| `target/debug/examples/echo_server` | `tddy-livekit-rpc-web` Cypress specs; a `Web tests` shard that runs those specs builds its own, so no Rust test job needs this one |
| `target/debug/tddy-remote-git-repo` | `tddy-worktree-service` `real_git_interop`, `remote_git_livekit_acceptance` and `tddy-session-lifecycle` `session_sync_livekit_acceptance` — LiveKit suites now run under Bazel, which stages the binary (`test_bins`); the `rust-fixture-bins` artifact keeps it for any cargo run |
| `target/debug/tddy-index-daemon` | `tddy-tools` `index_daemon_client_acceptance` |

Jobs get separate runners, so the build publishes these, and the rest of the staging list in
`ci.yml`, as the `rust-fixture-bins` artifact and each test job downloads them into
`target/debug`. They are stripped first (execution fixtures, nobody reads their
symbols) and the executable bit is re-applied on download, since artifacts are
zipped without permissions.

If you add a test that shells out to a workspace binary, add that binary to the
artifact — otherwise it will pass locally and fail in CI with "not built". The e2e archive builds only the packages that own e2e tests, so a binary of any other package
exists in the e2e shards only because it is staged. Tests reach these binaries through
[`tddy-workspace-bins`](../../../packages/tddy-workspace-bins/src/lib.rs)
(`workspace_bin` / `workspace_example` / `built_workspace_bin`), which resolves the profile
directory of the test's own executable (`std::env::current_exe()`) — `target/debug` under
`cargo test`, `target/release` under `--release` — or the directory `TDDY_WORKSPACE_BIN_DIR`
names when a job stages the binaries elsewhere. Search for `current_exe` and
`TDDY_WORKSPACE_BIN_DIR` as well as `target/debug/` when listing exec sites; the pin test
`scripts/workspace-bin-paths.test.ts` fails a test that joins a literal `target/debug` path to
reach a workspace binary.

Worth being explicit about the limit of this: because the runners are separate,
`Rust build` shares the *binaries*, not the compilation. `Rust tests` compiles its own test
targets from the cache. The e2e targets are compiled by a job of their own and shared with the
e2e shards as an archive (see [Rust tests and Rust e2e tests](#rust-tests-and-rust-e2e-tests)).

All three run in the **nix dev shell** via `./dev`, against the pinned
`flake.lock`. CI therefore uses the same rustc, clippy, bun and system libraries
you get locally — no second dependency list to keep in sync, and no class of
failure that only reproduces on a runner.

## Rust tests and Rust e2e tests

The Rust suite is three checks, split by **what a test needs to run**, not by how long it takes:

| Check | Runs | Needs |
|-------|------|-------|
| `Rust tests` | every test in neither e2e set | nothing outside the process, the files and the sockets it makes itself |
| `Rust e2e tests` | the e2e set | real infrastructure: a **live rust-analyzer**, or a **real `tddy-supervisor`, index-daemon, daemon or `tddy-coder` process** |
| `Rust LiveKit e2e tests` | the LiveKit set: `tddy-livekit-compat-tests` plus the testkit's own suites | a **LiveKit server in Docker** (one shared server for the leg) |

**`Rust tests` compiles its own test targets, sharded by package and windowed within a shard.** The
packages with test binaries are cut into 3 contiguous groups balanced by test binaries
(`nextest-windowed.ts --shard i/3`; the count is the length of `matrix.shard` in `ci.yml`), one
`Rust tests shard i/3` job each. It is by package, not nextest `--partition`, because `--partition`
cuts after every binary is built, and building is what fills the disk: even half of the ~1,250
binaries no longer fit one runner (run 41440040890, the runner itself out of disk). Each shard
restores its own `test-shard-i` cargo cache and runs the complement of the e2e set over the workspace in batches of packages
(`--batches <n>`, balanced by test binaries; `ci.yml` sets the count, currently 2 — a single batch ran out of disk even with incremental off). Each batch builds, runs, then deletes the test
binaries it built, as `cargo nextest list` names them, before the next batch starts. The shared
dependency artifacts stay for later batches, and `Rust build`'s fixture binaries are never touched.

The window exists because the workspace has about 1,070 test binaries (2026-10-23), each statically
linking its crate's dependency graph. Built all at once, they no longer fit the runner: `rustc` failed
with `No space left on device` after 110 GB was free at the start. A filterset does not help, because
nextest applies `-E` after building. Each batch keeps its JUnit report as
`target/nextest/ci/junit-<n>.xml`, which the shard uploads as `junit-rust-shard-i`. A `Disk after the tests` step prints `df` and `du -sh target`, and every batch prints
`df` after its deletion.

`--plan` prints the batches without building or running anything; `--shard 2/3 --plan` shows a shard's
packages. A malformed or out-of-range shard, or one left empty, is an error. To reproduce one batch
locally:

```sh
./dev bun scripts/nextest-windowed.ts --batches 1 --packages a,b -- --profile ci --locked -E "not ($e2e)"
```

Every job builds with `CARGO_INCREMENTAL: 0`: incremental state is scratch a one-shot build never
reuses, and it only costs disk and cache size.

Each shard is the only job that saves its `test-shard-i` cache (master only). Two writers on one key
would race. `Rust e2e test archive` restores `test-shard-1` read-only: the cache holds the third-party
dependency graph, common to every shard.

**One check stands for the shards**, as for e2e: `Rust tests` (`rust-test`) `needs` the shards, runs
with `!cancelled()`, publishes one report over every shard's JUnit and fails unless every job it needs
succeeded, so a failed shard cannot leave a skipped (non-blocking) check. The shard jobs are named
`Rust tests shard i/3`; none may take the name `Rust tests`.

**The e2e targets are archived, and only they are.** The `Rust e2e test archive` job runs
`cargo nextest archive -p <package>... --test <name>... --locked` as a step of its own — so the compile
is timed and visible while it runs — and uploads the result as `nextest-archive` (a zstd tarball of the
test binaries and the metadata nextest needs, kept one day, uploaded with `compression-level: 0` since
zstd output does not compress further). An archive of the whole workspace — 983 binaries — filled the
runner's disk while archiving (`No space left on device`, after the compile finished), and seven jobs
would each have downloaded and extracted it; the e2e targets are about a tenth of the binaries. The job
restores the `test-shard-1` cache read-only and runs in parallel with `Rust build` and the `Rust tests` shards. It prints
`df -h /` before the build and after the archive, and the archive's size, in its step summary.

The `-p`/`--test` arguments are **derived from `.config/rust-e2e.filterset`**, so the set is still written
once: `scripts/nextest-e2e-archive.ts` evaluates the filterset over the workspace's integration-test
targets and writes the arguments. It fails — and with it the job, with no fallback to archiving
everything — when the selection is empty; when a `binary()` or `package()` the filterset names matches no
test target (a stale entry cannot silently shrink the leg); or when the filterset could select a lib or
bin unit-test binary, which `--test` never builds. Packages are named with `-p` so a test target name
shared by two packages is built only where the filterset selects it. `scripts/nextest-e2e-archive.test.ts`
pins each of these, and runs the real filterset against the real workspace. A test in a unit-test
binary therefore cannot be e2e: give it its own file under `tests/`.

Each shard downloads the archive and runs `cargo nextest run --archive-file … --extract-to "$PWD"
--workspace-remap "$PWD"`; it compiles nothing. `--locked` belongs to the archive step: `run
--archive-file` rejects it. The archive is extracted into the workspace, so `target/debug` holds the
fixture binaries and the archive's own binaries side by side, as after a local build, and the JUnit lands
at `target/nextest/ci/junit.xml`. Every job runs on the same runner image at the same checkout path,
which is what lets paths baked in at compile time (`env!("CARGO_MANIFEST_DIR")`) stay valid.

**The e2e leg runs as shards.** Six `Rust e2e shard i/6` jobs each run `--partition hash:i/6` over
the e2e set. nextest hashes each *test* (binary id and test name), not each binary, so the serial
`rust-analyzer` group — 52 binaries, 320 tests, 24.5 minutes summed on master, and the entire run
phase when it was one process — is spread across the shards, and adding a binary rebalances nothing by
hand. Every shard is its own nextest process and so has its own copy of the group
(`max-threads = 1` is per process: one rust-analyzer indexing at a time per runner, which is what the
group protects). Shard count is the length of the
`matrix.shard` list in `ci.yml`; the partition reads it from `strategy.job-total`.

**One check stands for the shards.** Branch protection requires checks by name, so the shards must not
rename or remove `Rust e2e tests`. Shard jobs are named `Rust e2e shard i/6`; a job named
`Rust e2e tests` (`rust-e2e`) `needs` them, downloads every shard's JUnit, publishes **one** report named
`Rust e2e tests` (which is what `scripts/ci-status.sh` reads for counts and failing test names) and fails
unless every job it needs — `Rust build`, the e2e archive, every shard — ended `success`. It runs with
`!cancelled()` rather than the default, because a skipped job does not block a merge: without it, a failed
archive build would skip the shards and the check with them. Each shard fails its own job when nextest
failed, after uploading its JUnit as `junit-rust-e2e-shard-i`. The `Rust tests` shards upload `junit-rust-shard-i`. A failing shard shows up in
`scripts/ci-status.sh` as a failed `Rust e2e shard i/6` check with no annotations of its own; the failing
tests are listed under `Rust e2e tests`.

**Each set is written once: [`.config/rust-e2e.filterset`](../../../.config/rust-e2e.filterset) and
[`.config/rust-livekit-e2e.filterset`](../../../.config/rust-livekit-e2e.filterset).** The `e2e`
leg runs the first, and the unit leg runs the complement of both, all with `-E`, which nextest
combines with the profile's `default-filter` — so the exclusions below apply to every cargo leg.
The LiveKit set no longer runs under nextest at all: those 37 suites are `livekit` targets under
Bazel, and this filterset's job is to keep them out of the unit shards (`Rust LiveKit e2e tests`
runs them once, against one server). A test belongs in the e2e file when it **drives a live
rust-analyzer** (in `tddy-code-restructuring`: it uses the `tests/harness` module, which spawns the
server over a real cargo workspace) or **execs a real supervisor, index-daemon, daemon or coder
process**; a test that builds the same thing in process does not. A test belongs in the LiveKit file
only through its package: it is a suite in `tddy-livekit-compat-tests` (or the testkit's own suite
in `tddy-livekit-testkit`) whose job is to prove a LiveKit adapter connects and honours the RPC
contract — or one of the daemon, session-lifecycle and worktree-service suites named there
individually, the last crates whose LiveKit suites run against a server. The package terms carry
`not binary(…)` exclusions for the suites of those two packages that need no server
(`livekit_test_placement`, `livekit_tests_use_unique_rooms`, `unique_room`): they run in
`Rust tests`, and a new serverless suite of either package must join a `not` term or it runs in no
cargo leg — the script test `scripts/bazel-livekit.test.ts` ("and no other suite are selected by the
LiveKit filterset") fails when the filterset selects anything but the 37. Logic suites never go
there — they run in the crate that owns the logic, over a cheap
transport, in `Rust tests`. The logic suites still converting onto those transports are named in
`tddy-livekit-compat-tests`' placement test. The `tddy-e2e` package is named for its purpose, but
most of it — the gRPC and PTY workflow tests — runs the presenter in memory and stays in
`Rust tests`; only `stdio_remote_control_acceptance` (a real `tddy-coder`) is in the e2e set.

When you add a test that uses the restructuring harness or spawns one of those binaries, add its
binary to the e2e filterset. When you add a LiveKit contract suite, add it to
`tddy-livekit-compat-tests` — the package term in the LiveKit filterset selects it, and its Bazel
target (a `nonhermetic_tests` entry of the crate's `BUILD.bazel`) is what `scripts/bazel-livekit.sh`
runs. A `binary()` term is package-qualified whenever the binary name exists in more than one
package (`real_git_interop` is `tddy-worktree-service`'s, not `tddy-agent-launch`'s; a bare term
would drop the other package's suite from the cargo legs). LiveKit tests run in parallel; none belongs in a
serial test-group (any group with `max-threads = 1`). The script test
`scripts/nextest-serial-groups.test.ts` checks it, in the `Generated code` job: it fails if a binary that starts the
LiveKit testkit is put in a serial group, or if a serial group's filter names a binary or package
that does not exist.

A LiveKit test names its room with `LiveKitTestkit::unique_room("<purpose>")`, never a fixed
literal: on CI every LiveKit test runs in parallel against one shared server, so the room name is
the only thing keeping two tests apart (under nextest each test is its own process, so `#[serial]`
does nothing). Unique names are what make a server shared by the job, and tests running side by side, safe. The guard
test `livekit_tests_use_unique_rooms` in `tddy-livekit-testkit` fails on a fixed room. See
[testing.md](testing.md#test-rooms-come-from-unique_room).

**The `rust-analyzer` group.** `.config/nextest.toml` serialises the rust-analyzer binaries within a
nextest process (indexing is the contended resource, and two servers loading a crate graph can expire a
bounded indexing budget). It names 52 binaries; their 320 tests take about 5 s each, mostly
rust-analyzer's cold start, and sum to 24.5 minutes. That serial sum is the floor on a process's run
time, which is why the e2e leg is sharded: each shard holds about a sixth of the group.

**Whether `Rust e2e tests` is required is set in the repository's branch protection, not in
`ci.yml`**, so adding the check does not by itself change what `#automerge` waits for. Until it is
made required, a red `Rust e2e tests` does not block a merge.

### Where the e2e leg's time goes

- **Phases**, on every run: the e2e archive build is its own step in `Rust e2e test archive` (its
  duration is in the Actions step list while it runs, and in that job's summary afterwards, with the
  archive's size and the disk); each shard's own run is its `cargo nextest` step. The `Rust e2e tests`
  check's summary puts them together — the archive build, the slowest shard as the run phase, and a
  row per shard.
- **Per shard**, on each shard's step summary: the run's wall time, each test binary with its time and
  test count, the 20 slowest tests, and the `rust-analyzer` group's serial sum against the run's wall
  time. A shard whose wall time is much above its group's serial sum is waiting on something other than
  the group (CPU, or a slow test outside the group); a shard at about 100% is bound by the group, and more shards
  would help. Read from the JUnit nextest already wrote (`scripts/ci-e2e-timing.ts junit`), so it adds
  no run time.
- **Across shards**, on the `Rust e2e tests` summary: the same tables merged
  (`scripts/ci-e2e-timing.ts merge`), which is where an uneven partition shows.
- **Live**, in each shard's log: the `ci` profile prints failures, retries and any test still running
  after 60 seconds (`status-level = "slow"`, `slow-timeout`), so a slow test is named while the run is
  still going. The LiveKit suites run under Bazel (`--config=livekit`, four tests at a time against
  the one server); a stuck one is the leg's problem, named in its log.
- **Compile share**, on demand: dispatch the workflow manually (a person, not `#forcebuild`'s bot
  dispatch) and the `Rust compile timings` job
  runs `cargo test --no-run --workspace --locked --timings` **cold**, uploads the HTML as the
  `cargo-timings` artifact and writes how much of the compile went to e2e test targets, to other test
  targets and to everything else (`scripts/ci-e2e-timing.ts compile-share`). It never runs on a push
  or a PR. The e2e set is evaluated from `.config/rust-e2e.filterset` itself (`binary()`,
  `package()`, `kind(test)`, `and`/`or`/`not`), so the two cannot drift.
- **The gate**: splitting the compile by test target is worth its ~12 manifests and ~77 `[[test]]`
  stanzas only if the e2e leg would skip at least **25%** of its compile; the summary says `proceed`
  or `stop`. Filterset binaries missing from the report are named, so a renamed test binary shows up
  rather than silently counting as zero.

## Web checks

Every JS workspace package in the root `package.json` `workspaces` is built, linted and tested by one
workflow, `.github/workflows/web.yml`, and the Storybook by `.github/workflows/storybook.yml`. Neither
names a package: `scripts/web-ci.ts` discovers them from `workspaces` and each package's own
`package.json`, so adding a package needs no CI edit.

| Check | What it runs |
|-------|--------------|
| `Web build` | `bun scripts/web-ci.ts build`: every package's `build:ci` script |
| `Web lint` | `bun scripts/web-ci.ts lint`: every package's `typecheck` script; then the web rule tests (`web-ci`, `web-workflows`, `web-package-boundary`, `livekit-import-boundary`, `livekit-rpc-package-name`) |
| `Web tests shard i/3` | this shard's share of the affected packages' suites |
| `Storybook build` | `build-storybook` of the package named by `STORYBOOK_PACKAGE` in `storybook.yml`, when that package is affected |

All four sit behind `build-gate.yml`, as every other check does: a draft skips them unless it carries `#forcebuild`.

**What a package declares.** `build:ci` (built by `Web build`; the shards that need the bundle run the same command), `typecheck` (a package without one, or whose typecheck fails today, is listed in `scripts/web-lint-exclusions.json` with its reason and the `docs/dev/todo/` record that removes it; a listed package is skipped. `lint` fails on a package that has no `typecheck` and is not listed, and on an entry naming a package that no longer exists), `test:ci` (its unit suites, writing JUnit XML under `reports/junit/`), `cypress:component:ci` (its specs under `cypress/component/` are discovered and dealt to the shards), and `tddyCi.needs` — what its tests need prepared: `web-bundle` (runs every `build:ci`), `tddy-coder` (builds `target/debug/tddy-coder`), `echo-server` (builds `target/debug/examples/echo_server`), `livekit-image` (pulls the LiveKit image).

**Affected packages.** Each shard runs `scripts/web-ci.ts plan`, which asks `scripts/web-affected.ts` for the packages the PR's diff affects; pushes to `master` and dispatches take every package. A package is affected when a file under its directory changed; when a workspace package it depends on is affected, transitively (`workspace:*` in `dependencies` or `devDependencies`); or when a global input changed: root `package.json`, `bun.lock`, `bunfig.toml`, `flake.nix`, `flake.lock`, `web.yml`, `storybook.yml`, `build-gate.yml`, `scripts/web-affected.ts`, `scripts/web-ci.ts`, `scripts/web-package-boundary.ts` or `scripts/vite-prebundle.ts`.

**Pre-bundled dependencies.** Every package's `vite.config.ts` takes its `optimizeDeps` from `scripts/vite-prebundle.ts`: the specs, support files and sources as scan entries, and the heavy dependencies the package can resolve as `include`. Without it, Vite under Cypress could meet a dependency mid-run, re-optimise and reload, and the spec in flight failed with "Failed to fetch dynamically imported module …/cypress/support/component.ts".

**When a dependency still escapes the pre-bundle.** The same file's `prebundleDiagnostics()` plugin, in every package's `vite.config.ts`, names it. Cypress keeps the Vite dev server's own output out of the job log, so the plugin prints its own lines on stderr, all prefixed `[vite-prebundle] <package>:` — one `watching the dependency optimiser` line per dev server, then `dependency discovered mid-run: <name> (<resolved path>)` for each dependency the pre-bundle missed, `re-optimised and reloading the page; dependencies discovered mid-run: <names>` for the reload that kills the spec in flight, and a copy of any Vite optimiser warning or error (a failed scan, for one). The shard also writes them to `reports/vite-prebundle/<package>.log`, uploaded as `vite-prebundle-web-shard-i`. To diagnose a red shard that failed at spec load, grep its "Run this shard's suites" log for `[vite-prebundle]`, then add the named dependency to `PREBUNDLED` (or its importer to the scanned `entries`). The plugin only observes; it never fails a run.

**Sharding.** The affected packages are sorted by name; unit suites go whole to shard `index mod 3`, and every affected package's component specs are pooled, sorted and dealt one by one the same way. A shard installs Cypress, builds Rust fixtures or pulls the LiveKit image only when its own share needs them. A shard with nothing to run passes without running anything. Each shard publishes its JUnit XML as a `web shard i report` check (not the job's name) and uploads it as `junit-web-shard-i`.

`scripts/web-workflows.test.ts` pins this shape: no `web-*.yml` per-package workflow, `web.yml` with the build, lint and three shard checks, `storybook.yml` with `Storybook build`.

## Web-only and docs-only PRs

The build gate classifies every `pull_request` run into one of three **CI modes** from the PR's
**cumulative** changed-file list — every file changed between the merge-base with `master` and the
PR head (`scripts/ci-web-only.ts --master origin/master --head <sha>`, printed beside `build` and
`profile` as `needs.gate.outputs.mode`). The whole stack decides the mode: a frontend-only PR
stacked on an unmerged Rust-changing PR classifies `full` — the master snapshot its web shards
would use lacks the parent's Rust changes — while a stack that is web-only all the way down keeps
the fast path. A push to `master` or a manual dispatch is always `full` — the
classifier is consulted only for PRs.

| Mode | When | What runs |
|------|------|-----------|
| `full` | anything the allowlist does not recognise, an empty diff, and every push/dispatch | everything, exactly as before this section existed |
| `web-only` | every changed path is a JS workspace package (the root `package.json` `workspaces` list) or a recognised web CI input, none is a [Rust input inside a web package](#rust-inputs-inside-web-packages), and at least one path is a web one | every web check, with the Rust jobs skipped and the web shards staging their Rust binaries from the `snapshot` release |
| `docs-only` | every changed path is `docs/**` or a `*.md` file | `Generated code` and `Web lint` only — the Rust jobs, `Web build`, the `Web tests` shards and `Storybook build` all skip |

**Fail-closed by design.** The classifier recognises the JS workspace package directories, the web
CI inputs (`root package.json`, `bun.lock`, `bunfig.toml`, `web.yml`, `storybook.yml`,
`scripts/web-affected.ts`, `scripts/web-ci.ts`, `scripts/web-package-boundary.ts`,
`scripts/vite-prebundle.ts`) and the script tests the `Web lint` job runs — and **nothing else**.
Any Rust crate path, `proto/`, `Cargo.*`, `flake.*`, `.github/workflows/ci.yml`/`build-gate.yml`/`snapshot.yml`,
`scripts/ci-*`, `scripts/snapshot-*`, `install`, an unknown top-level path, or an empty diff is
`full`. `ci.yml` and `build-gate.yml` are deliberately excluded: the machinery that decides the
mode always re-runs the whole gate it gates. The classification is pinned per trigger family by
`scripts/ci-web-only.test.ts`, and the cumulative merge-base rule by
`scripts/ci-web-only-stacked.test.ts`.

### Rust inputs inside web packages

Some paths inside a web package belong to Rust, so a change to one (edit, deletion or rename) is `full`:

- everything inside a Cargo workspace member (the root `Cargo.toml` `members`), such as
  `packages/tddy-desktop/src-tauri`. A `.md` file there is still documentation;
- the fixtures and manifests that Rust tests read, listed in `RUST_TEST_INPUTS` (`scripts/ci-web-only.ts`);
- any `BUILD.bazel`.

A web package that hands a new file to a Rust test exports it from its `BUILD.bazel` with `exports_files` and adds it
to the list. `scripts/ci-web-only.test.ts` fails when an exported file is not listed, when a listed file is missing, and
when such a `BUILD.bazel` declares anything but `exports_files`.

**Where a web-only PR's binaries come from.** The suites a web shard runs exec workspace binaries
(`tddy-coder`, `examples/echo_server`). On a `web-only` PR those cannot have changed — any path
that could reach them is `full` — so the shard stages them from the rolling `snapshot` release:
it downloads `tddy-snapshot-x86_64-unknown-linux-gnu.tar.gz`, verifies it against that release's
`SHA256SUMS`, and unpacks `tddy-coder` and `examples/echo_server` into
`TDDY_WORKSPACE_BIN_DIR`. There is **no cargo-build fallback**: a missing, unreadable or
incomplete snapshot fails the shard naming the release. A `full` run builds the same binaries
from its own commit, exactly as it always did. The snapshot tarball carries `examples/echo_server`
for this — staged beside the shipped set from the same release build (`ci.yml`'s
"Stage the release set" step), so the asset the web side consumes is complete.

**Version skew, and why it is safe.** A web-only PR tests its TypeScript against snapshot
binaries that may be newer than the PR's base. That is safe by construction of the allowlist: a
web PR cannot change a proto, a Rust RPC or the generated contract a binary serves (all force
`full`), so the only skew left is a snapshot newer than the PR expects — the same direction
master itself tests after merge. The rolling release is deliberate; no base-pinned snapshot is
fetched.

**Reading a web-only PR's checks.** The skipped Rust checks (`Rust lint`, `Rust build`, the test
and e2e legs, the arm64 build, the VM suites) report as **skipped**, and GitHub counts a skipped
check as satisfied — that is the accepted trade, not an accident. Green on a web-only PR means:
`Generated code` and the web checks passed, and the Rust jobs did not run because the diff could
not have changed a Rust outcome. A change that later touches a Rust path flips the mode back to
`full` and everything runs again.

## Bazel check

`.github/workflows/bazel.yml` runs beside the cargo checks. cargo is still the build of record: `Bazel` is
**not a required check**, the snapshot release waits only on `CI` and `Web`, and a red `Bazel` run blocks no
merge. What it proves is that every Bazel target still builds, in the default configuration and as master ships it,
and that the hermetic, `host-tools`, `host-root` and `cgroups` tests among them pass.

**It does not run on pull requests by default** (operator decision, 2026-12-26): beside the cargo checks it took more
runners than CI has. To run it once on a pull request's head, draft or ready:

```bash
gh pr comment <N> --body '#forcebazel'
```

`.github/workflows/forcebazel.yml` checks the commenter's permission (`write`, as for `#forcebuild`), dispatches
`bazel.yml` on the head branch and reacts 🚀 (😕 on failure). It also posts the commit status `Bazel` on the head as
pending, because GitHub does not list a dispatched run among a PR's checks; the run's last job, `Bazel result`,
posts the outcome when the run ends, failed and cancelled runs included. The shards' own checks stay on the run's
page, and their results are posted beside `Bazel` as `Bazel / tests shard i/4`. The run reports itself because a `workflow_run` listener was not told about run 51953621325, which
`GITHUB_TOKEN` had dispatched (by our reading of GitHub's rule that the token's events start no workflow).
**A dispatch runs the branch's own `bazel.yml`**, so a branch that has not merged `master` since `Bazel result` was
added keeps its status at pending: read its run instead. Unlike `#forcebuild` the comment is **not sticky**: a later push is not built until someone
comments again, and a second comment replaces the run in flight. It works once this workflow is on `master`, not on
forks, and it runs the branch as it is, not merged into its base. Use it where Bazel matters: a change to a
`BUILD.bazel`, a `.bzl`, `MODULE.bazel` or this check. For now only the `#bazel-only-rust` streak uses it.

| Job | What it does |
|---|---|
| `Bazel selection` | `bazel query //...` and `scripts/bazel-affected.ts`; uploads the list as the `bazel-selection` artifact |
| `Bazel shard 1/4`…`4/4` | builds and tests its share of the list (`scripts/bazel-shards.ts`, then `scripts/bazel-acceptance.sh`), converts the test logs to JUnit (`scripts/bazel-junit.ts`), annotates the failed tests on its own job and keeps its counts and failures as the `bazel-report-i` artifact |
| `Bazel release build` | `scripts/bazel-release-check.sh`: the list's libraries and binaries with `-c opt` |
| `Bazel lint` | `scripts/bazel-lint.sh`: clippy with `-Dwarnings` and rustfmt over every Rust target, whatever the selection ([bazel.md § Lint](bazel.md#lint)) |
| `Bazel cache` | on a `master` push only: fetches every download and saves the cache. Not part of `Bazel`: a failure here turns the run red, not that check |
| **`Bazel`** | the check itself: fails when the gate, the selection, a shard, the release build or the lint failed or was cancelled |
| `Bazel result` | on a dispatch off `master` only: posts `Bazel`'s outcome as the commit status `Bazel`, and each shard's as `Bazel / tests shard i/4`. The one job with `statuses: write` |

- **When**: a push to `master`, a `#forcebazel` comment and a manual dispatch. Each builds every target.
  `#forcebuild` does not start it.
- **Where**: GitHub's Ubuntu 24.04 x86_64 runner (`ubuntu-24.04`, pinned) with the image's bazelisk, pinned to
  `.bazelversion`. The C/C++ toolchain, fontconfig and the media libraries come from Bazel (#1369); the jobs that
  build install only `pkg-config`, `zsh`, and what the `host-tools` tests run (`tmux`, OpenSSH, `ripgrep`).
  `tddy-desktop` builds and tests there too, against a sysroot of its own that Bazel assembles from pinned packages
  ([bazel.md § The desktop sysroot](bazel.md#the-desktop-sysroot)); no job installs a GTK or WebKit package.
- **What**: `bazel query //...` gives the graph, and `scripts/bazel-affected.ts --all` lists every target. The script
  can also pick the targets from a PR's cumulative diff; no run uses that while the check runs on request only
  (fail-closed to a full build on `MODULE.bazel`, `bazel/`, `*.bzl`, `Cargo.lock`, any
  `Cargo.toml`, `.bazelrc` and the check's own files). The selection rules: [bazel.md § CI](bazel.md#ci). The
  `Bazel selection` log prints the list; each shard's log prints its share.
- **Shards**: a package's targets stay on one shard; packages are weighed by their test targets and dealt heaviest
  first. Shards share no build output, so a crate two shards depend on is compiled in both. As one job a full run
  took 62 to 75 minutes (2026-12-26). **Four shards is a first count, not a measured one**: the count is the
  `matrix` in `bazel.yml`, to be set from the time each shard of a full run takes.
- **Capability tests**: each shard calls the runner with `--capabilities host-tools,host-root,cgroups`
  ([bazel.md § Non-hermetic tests](bazel.md#non-hermetic-tests)). For the jail suites it sets
  `kernel.apparmor_restrict_unprivileged_userns=0`, without which they skip themselves, and runs the step inside a
  `systemd-run -p Delegate=yes` unit, after shutting down any running Bazel server, so the tests get a cgroup
  subtree they may write. `build:ci` keeps Bazel on `processwrapper-sandbox`: lifting the restriction would
  otherwise move every action and hermetic test to `linux-sandbox`. A test of these three sets that skips itself
  fails the run, which names it: the runner reads the targets' logs.
- **Coverage capture**: the shard whose share builds `tddy-tools` then runs `scripts/bazel-coverage-check.ts`: a
  real `tddy-tools analyze coverage` and `report` of `packages/tddy-code-analysis` through Bazel, which checks that
  both kinds of harness ran and passed, that sources are named by their repository paths and that the report joins
  them. Nothing else runs a real capture. It builds the crate and its dependencies a second time, instrumented:
  about 60 MB of outputs, 84 s cold and 17 s of tests on a developer host with 8 jobs; a runner's time is not
  measured. The step has a time limit of its own. Pinned by `scripts/bazel-coverage-check.test.ts`, in
  *CI script tests*.
- **Test results**: Bazel's `test.xml` has one case per target, so each shard reads the `test.log`s and publishes
  one case per Rust test. `scripts/ci-status.sh` prints each shard's counts, and `--failures` the failing tests,
  from the `bazel-report-i` artifacts of the newest Bazel run on the head.
  A target that crashed or timed out with no failed test is reported as a failed case named after the target. A
  target that does not build has no log and no case: the shard's build step names it.
- **No check run of their own**: the shards used to publish one each (`action-junit-report`). A check run made with
  the workflow token goes into whichever workflow's check suite GitHub picks, and on #1399 they were listed under
  `Storybook`, where they read as its failures. So a shard only annotates its own job (at most ten failed tests,
  GitHub's limit per step; the artifact has them all), and the results are commit statuses, which belong to no
  workflow. They appear when the whole run has ended, not shard by shard, and only on a dispatch off `master`: on
  `master` the shard jobs already show under `Bazel`. A shard that ran no test, or was skipped, gets no status; a
  cancelled or timed-out one is `error`. A status the earlier run posted on the same commit stays until a later
  run posts that shard again.
- **No retries**: a test that fails once fails the check, unlike under nextest's `ci` profile. A flaky test is red
  and gets a real fix ([Flaky tests](#flaky-tests)).
- **Release build**: master ships `-c opt`, where debug assertions are off, and code under
  `#[cfg(debug_assertions)]` that is still called there breaks only then (#1323). The script first proves that
  `//tools/release-canary:debug-only-call` builds by default and fails with `-c opt`, then builds the selection's
  `build` lines in one call. Tests ship nowhere and are not built twice. It runs on x86_64, so a break that only
  an arm64 release build sees is still first seen on `master`. The canary is `manual`, so a change to it selects
  every target instead.
- **Lint**: `Rust lint` in `ci.yml` is still cargo's and still the required check; `Bazel lint` runs beside it, so
  one head shows both. It takes rustc, clippy and rustfmt from Bazel's toolchains, and `-Dwarnings` with clippy's
  defaults, as cargo's does. It does not wait for the selection, so it also runs when the selection is `none`.
- **Reading it**: a `none` selection passes with the notice `no Bazel target affected`. The named capabilities'
  tests run after the hermetic ones — `qemu`'s with the QEMU of `//bazel:qemu`, which Bazel builds — and
  `seatbelt` is built, never run here.
- **Cache**: every job restores the newest `bazel-v1-…` entry, which holds Bazel's repository cache (the
  downloads); only `Bazel cache`, on a `master` push, saves one, and `Bazel cache retention` then deletes the older
  ones — see the `bazel-` row of [Caching and the 10 GB budget](#caching-and-the-10-gb-budget). Builds are not
  cached between runs: CI keeps no disk cache (`common:ci --disk_cache=`), because a second copy of every output
  filled the runner's disk (108 GB free after the reclaim, full at action 12,172 of 12,751), so every run compiles
  every action it selects. The logs print `df -h /` before and after each build.
- **Concurrency**: a second `#forcebazel` on a PR replaces its running `Bazel`; a push does not. `master` runs queue
  instead, since each is the one that saves.

The selection and the workflow are pinned by `scripts/bazel-affected.test.ts`, `scripts/bazel-ci.test.ts`,
`scripts/bazel-cache-ci.test.ts`, `scripts/bazel-shards-ci.test.ts`, `scripts/forcebazel.test.ts`,
`scripts/ci-status.test.ts`, `scripts/bazel-release-check.test.ts` and `scripts/bazel-lint.test.ts`; the
splitter and the report by `scripts/bazel-shards.test.ts` and `scripts/bazel-junit.test.ts`. All run in
*CI script tests*.

## Generated code

`Generated code` regenerates every committed `*_pb.ts` and fails if the result
differs from what is committed. Before it existed, nothing did: a proto could
change and the TypeScript describing the same wire contract could stay behind
indefinitely, so a package could silently describe a different contract than the
daemon serves.

The directories it covers and the `buf generate` invocations that produce them
are listed in [`scripts/generated-code.manifest`](../../../scripts/generated-code.manifest).
Several of them are generated from **more than one proto root**, which the
per-package `bun run generate` scripts used to get wrong — each named a single
root and therefore could not reproduce its own directory.

| Directory | Generated from |
|-----------|----------------|
| `packages/tddy-web/src/gen` | `tddy-service/proto` |
| `packages/tddy-rpc-web/src/gen` | `tddy-rpc/proto`, `tddy-livekit/proto/test` |
| `packages/tddy-livekit-rpc-web/src/gen` | `tddy-livekit/proto`, `tddy-rpc/proto`, `tddy-service/proto/terminal.proto` |
| `packages/tddy-rust-typescript-tests/gen` | `tddy-service/proto` |

**Only TypeScript is listed, because only TypeScript is committed.** The Rust
bindings come from the `build.rs` passes in `packages/tddy-service`, which write
into `OUT_DIR` on every build — they cannot drift, and
`packages/tddy-service/src/gen` holds a `.gitkeep` and nothing else.

The check is a full directory comparison, not a per-file diff, so it catches all
three shapes of drift:

| Report | Meaning |
|--------|---------|
| `~ file` | committed, but the proto has moved on — regenerate |
| `+ file` | the protos generate it and it was never committed |
| `- file` | committed, but no proto generates it any more — the `.proto` was deleted and the generated file outlived it |

The same script is what a developer runs to fix a failure, so there is one
answer to "what should be committed":

```bash
scripts/generated-code.sh check                 # what CI runs
scripts/generated-code.sh check --show-diff     # + the full diff of each stale file
scripts/generated-code.sh write packages/tddy-web   # regenerate one package in place
bun run --filter tddy-web generate              # the same thing, from the package
```

`buf` and `protoc-gen-es` come from `node_modules/.bin`, pinned by `bun.lock`.
The nix shell also carries a `buf`, deliberately not used: a second version would
be a second answer to what should be committed. (They currently agree — 1.67.0
and 1.66.1 produce byte-identical output for this repo's protos — but nothing
would report it if a future bump made them disagree.)

The gate has a **self-test**, `scripts/generated-code.test.ts`, run as its own
step before the check. It builds a throwaway repo with one proto, regenerates it
through the gate's own `write` mode, and asserts the gate passes on that and
fails on each of the three drift shapes. Without it, a gate that stopped
comparing would report "no drift" forever.

## Reading results

### From a terminal or an agent

```bash
scripts/ci-status.sh              # current branch's PR: checks + pass/fail counts
scripts/ci-status.sh --failures   # + failing test names, files, assertion messages, log tails
scripts/ci-status.sh --watch      # block until the run finishes, then report
scripts/ci-status.sh 396          # a specific PR
```

On a **draft** PR, check first that it is being built at all — see [Draft PRs](#draft-prs).

The counts and the failing test names of `CI` and `Web` come from check runs published by
`mikepenz/action-junit-report`, so they are available over the API — no artifact
download, no log scraping. The `Bazel` shards publish none ([Bazel check](#bazel-check)): the script downloads their
`bazel-report-*` artifacts. The underlying calls, if you want them directly:

```bash
gh pr checks                                     # per-check status
gh api repos/{owner}/{repo}/commits/$SHA/check-runs \
  --jq '.check_runs[] | "\(.name): \(.output.title)"'   # "N tests run, M passed, K failed"
gh api repos/{owner}/{repo}/check-runs/$ID/annotations  # one annotation per failed test
gh run view $RUN_ID --log-failed                 # raw log of failing steps only
```

Raw JUnit XML is also uploaded as the `junit-rust-shard-i` (one per shard), `junit-rust-e2e-shard-i` and `junit-<package>` artifacts (one per web package check)
(14-day retention) for anything the API does not cover:

```bash
gh run download $RUN_ID --pattern 'junit-rust-shard-*'
```

## What the gate does not cover

The gate is scoped so that **red always means a regression**. These are excluded
deliberately, and each exclusion is coverage you still have to get locally:

| Excluded | Why |
|----------|-----|
| VM-backed tests (`./vm-tests`) | `#[ignore]`d by design; need a QEMU guest and a base image that is never downloaded. Four of the ten suites run, in part or whole, in the separate VM workflow below |
| cgroups sandbox tests | Need root and a writable cgroup root; the backend reports itself available on any Linux, then EPERMs at spawn |
| One `tddy-sandbox-recipes` path test | Asserts a macOS-only path layout |
| `sandbox_runner_stdio_acceptance::echoes_a_message_over_sandbox_service_served_over_stdio` | Fails unprivileged with "tool ipc server exited before bind" even with the runner binary staged; survived two retries. Only this one test is skipped — the other two in the binary pass. Tracked in `docs/dev/todo/`; the intended fix is a VM-backed job, not a permanent exclusion |
| Cypress **e2e** specs | Storybook build plus a real xterm.js WebGL context; not yet verified on a runner |
| `tddy-desktop` tests | It has none that run without Tauri; its check only installs the workspace. Its front end is tddy-web's bundle, which its `package.json` does not depend on, so a tddy-web change does not run its check (`docs/dev/todo/2026-11-07-desktop-check-does-not-follow-the-tddy-web-bundle.md`) |
| Web checks on a Rust-only change | `tddy-livekit-rpc-web`'s Cypress specs exec `echo_server` and `tddy-rust-typescript-tests` spawns `tddy-coder`, but the detector sees only JS workspace paths, so a change to those crates runs neither (`docs/dev/todo/2026-11-07-web-checks-ignore-the-rust-binaries-they-exec.md`) |

The Rust exclusions live in `.config/nextest.toml` under `[profile.ci]`
`default-filter`, each with its reason. Keep that list short — every entry is a
hole in the gate. Removing one is the preferred fix; suppressing a newly failing
test there is not.

## VM tests (separate workflow)

`.github/workflows/vm-tests.yml` runs the QEMU-backed production tests, and it
is **not a required check**. Separate from `ci.yml` on purpose: these boot real
guests, and a CI run should report its own result rather than stay in progress
until a VM finishes.

Only the chain leg needs anything from CI, and only that leg waits for it —
`scripts/wait-for-rust-build.sh` polls for the `tddy-dist` artifact `Rust
build` publishes for the same commit. Its hour is not a total; it starts when
the build stops being queued. A build waiting for a runner is therefore waited
for however long the queue takes — the leg's own `timeout-minutes` ends that —
a build that has been running for an hour fails, an hour in which no run of
the commit builds fails too, and a build that failed ends the wait at once.
Cancelled CI runs of the same
trigger and commit — the stale twin a draft-gate race leaves behind — are
ignored when it picks the run, since their `Rust build` never completes. So is a run whose `Rust
build` was skipped or that finished without one — the `ready_for_review` run of a PR readied after
its push, which is newer than the push's run and skips every Rust job: the candidates are tried
newest-first, and the first that builds, or is still running and may, is the one waited on. The two cheap legs start
immediately. The alternative is `workflow_run`, which would give a real
dependency edge instead of a poll, but GitHub always takes a `workflow_run`
workflow from the **default branch**: the file could not be changed and tested
from a PR, and its runs do not appear in the PR's checks.

They run on pull requests **and on pushes to `master`**.

Every leg runs `scripts/bazel-vm-tests.sh` (below), so Bazel builds what it tests:
the job sets up Bazel with `.github/actions/bazel-setup` (the repository cache
`bazel.yml` saves on master is restored, never saved; there are no build outputs to
restore, so each leg compiles its test targets). On Linux the tests start the QEMU
of `//bazel:qemu`, which the script builds; `xorriso` and ssh come from the nix dev
shell the script runs in.

Three legs boot guests, out of the ten suites in `./vm-tests`: two that a bare
cloud image can reach, and one that bakes the full chain. A fourth boots none. All
four are legs of one matrix job, so they share the KVM handling:

| Check | Runs | Proves |
|-------|------|--------|
| `VM boot control` | all of `vm_boot_control_acceptance` (6 tests) | The launcher, serial-console control, 9p, SSH login with the per-VM key, graceful shutdown |
| `Cloudinit VM boot` | one test of `cloud_init_acceptance`, `a_baked_prepared_base_boots_as_a_vm_that_answers_over_ssh` | That a bake produces a *usable* layer: cloud-init bakes a prepared base, a VM is created from it, boots, and answers `id -un` over SSH as the account the bake provisioned |
| `Cloudinit + nix + tddy` | all of `tddy_image_chain_acceptance` (1 test) | Cloud-init layers all the way to a serving daemon: bake `tddy-nix-base`, bake the test host on it, install the binaries with the real `./install --systemd --headless`, then assert the supervisor is `active` as `root`, the daemon dropped to `tddy`, and the daemon **answers HTTP on its own web port** — a process in the table proves it started, only a response proves it serves |

| `VM images (qemu-img)` | every qemu target's tests that are not `#[ignore]`d (81), then `vm_library_acceptance`'s one ignored test | Overlays, the image library, manifests, seed ISOs: what drives `qemu-img` and boots nothing. The Bazel check runs these too, with the QEMU of `//bazel:qemu` |

None of the three guest legs bakes an image chain by hand, and none needs a pre-baked one.

### Running the suites with Bazel

`scripts/bazel-vm-tests.sh` is the one way they are run: by this workflow, by
`./vm-tests` and by `./run-vm-testkit`.

```bash
scripts/bazel-vm-tests.sh --list
./dev scripts/bazel-vm-tests.sh vm_boot_control_acceptance [--expect 6] [--filter <test name>]
./dev scripts/bazel-vm-tests.sh --all        # every suite with ignored tests
./dev scripts/bazel-vm-tests.sh --qemu-img   # the tests that boot nothing
```

A suite is a `nonhermetic-test-*` target of an acceptance list whose source has
`#[ignore]`d tests. The script runs the targets one at a time (`--local_test_jobs=1`
and `--test-threads=1`: the guests bind fixed host ports), streams their output,
never takes a cached result, and hands the tests the caller's `PATH`,
`TDDY_VM_REPO_ROOT` (a test compiled by Bazel cannot find the repository from its
own manifest path) and `TDDY_CLOUDINIT_BASE_IMAGE`. A target gets 90 minutes, and
10 hours for the three suites that build inside a guest.

It fails a run in which no test passed, a target passed none, fewer targets reported
than were asked for, Bazel reported a cached result, a test printed that it is
skipping, or the number passed is not `--expect`'s.

### Where the deployed binaries come from

`Rust build` stages them from the build it already performs — in the run's own
profile (debug on a PR, release on master, see [Master builds
release](#master-builds-release)): the five binaries `recipes::deployed_binaries`
names plus the four files `./install` reads out of a checkout, uploaded flat as
`tddy-dist`. The chain leg downloads it, points `TDDY_PREBUILT_DIST_DIR` at it,
and `BuiltBinaries::from_dist_dir` checks it is complete before a guest boots.
The set carries no loader closure: Bazel links the binaries against its Debian
Bullseye sysroot and the system loader, so the guest has everything they name.
(`from_dist_dir` still carries a `nix-closure.tar.gz` that a dist directory holds.)

The profile is deliberate. On a PR the leg asserts wiring — the unit, the
privilege drop, the daemon serving — none of which changes with opt-level, and
a second full compile in release bought none of it. On master the staged set is
release, because master builds and tests release and the leg should install what
the release pipeline will ship. The gap a PR run still leaves — nothing there
proves the *shipped* artifact installs and serves, so a release-only failure (an
optimisation-level miscompile, a bug masked by `debug_assertions`) would go
unseen on a PR — is closed by master's own run and by the release-artifact smoke
test at publish time (#snapshot 3/4), not by compiling release on every PR.

It deliberately does **not** use the testkit's builder guest either. That guest
exists because a macOS host cannot emit Linux ELF — not a constraint on an
x86_64 Linux runner, where the compile takes minutes rather than the hours the
guest spent realising a dev shell over slirp first. The builder path keeps its
coverage in `vm_cgroups_acceptance`, which is where a developer on Apple silicon
needs it.

### arm64

`Rust build (arm64)` builds the same binaries with Bazel on `ubuntu-24.04-arm`.
Native, not emulated: Bazel builds for the host it runs on, and GitHub's arm64
Linux runners are free for public repositories. `bazel.yml` runs on x86_64 only,
so no Bazel cache is saved for arm64 and this job downloads its toolchain and
crates on every run.

It builds and nothing more, because **an arm64 hosted runner has no `/dev/kvm`
node at all** — measured, not assumed:

```
arch: aarch64   kernel: 6.17.0-1022-azure   cpus: 4   mem: 15Gi   disk: 145G (109G free)
ls: cannot access '/dev/kvm': No such file or directory
qemu-system-aarch64: failed to initialize kvm: No such file or directory
```

So no VM test can run there: QEMU would fall back to TCG and blow every boot
budget by an order of magnitude. aarch64 guests remain a developer-machine
concern. (Both runner classes report the same 145 G disk with ~110 G free, which
is far more headroom than the VM legs need.)

### Two traps this workflow guards against

**KVM is optional to the code and mandatory in practice.** `VmAccel::host_default()`
falls back to `Tcg` when `/dev/kvm` cannot be *opened* — and `/dev/kvm` on a
GitHub runner is `root:kvm 0660`, visible but not openable. That fallback is
correct but roughly an order of magnitude slower, which would blow the suite's
180-second boot budget. The workflow installs a udev rule making the node `0666`
and then **fails fast** if a read-write open still does not succeed, so a runner
without virtualisation reports that in seconds instead of running out the leg's
timeout.

**A missing image used to pass.** Every one of these tests opened with
`let Some(base_image) = configured_base_image() else { eprintln!(...); return; }`,
so an unset variable or a failed download yielded a green check that booted
nothing — and an unset variable is exactly what a typo or a failed download
produces, which is when a green result misleads most. They now call
`require_base_image()` (`tddy-vm-testkit/src/env_file.rs`), which panics naming
the variable, so an unconfigured prerequisite is a red test.

Reporting a *deliberate* absence stays where it belongs: `scripts/bazel-vm-tests.sh`
checks the variable once, up front, and says so in one line rather than each test
deciding for itself.

Each leg also passes its `expected_passing` to the script as `--expect` (6, 1, 1,
and 81 then 1 for the `qemu-img` leg), so a filter that matches nothing, a suite
that lost tests or a test added to the `qemu-img` set turns the leg red until the
number is brought up to date. A false green is worse than a red one.

### What it would take to run the rest

| Suite | Blocker |
|-------|---------|
| `tddy_host_vm_acceptance` (the bake) | Several hours even accelerated: installs a 9p kernel, installs Nix, and runs a cold `./release` of the whole workspace including `libwebrtc` inside a guest with 2 vCPUs and 8 GB. Per `docs/ft/vm/tddy-vm.md`, it has never been run end to end. Its output is a multi-GB qcow2 chain that does not fit the 10 GB Actions cache, so it would need external blob storage (ghcr.io via ORAS, or Releases) |
| `vm_cgroups_acceptance`, and the follow-on `tddy_host_vm_acceptance` tests | Consume a baked prepared-base. `vm_cgroups_acceptance` shares its chain with the `Cloudinit + nix + tddy` leg, so what blocks it now is only its extra per-test guest boots, not the bake |
| `cloud_init_acceptance` (the two tests CI does not run) | Nothing structural — each bakes from the bare cloud image like the one that does run. They are left out because a second and third bake buys inspection of an artifact the `Cloudinit VM boot` check already boots |
| the two `tddy-vm-build` CLI suites | Not yet triaged for whether they transitively need a baked base |

## The shared LiveKit server

The `Rust LiveKit e2e tests` leg runs the whole LiveKit set through `scripts/bazel-livekit.sh`, which
owns the server: with `LIVEKIT_TESTKIT_WS_URL` set it uses that server and leaves it running; without
it, the script starts one with `scripts/livekit-ci-server.sh` and stops it on every exit, a failed run
included. `start` runs the pinned image, waits for the Twirp API (bounded by
`LIVEKIT_CI_READY_TIMEOUT_SECS`, default 60; on timeout it prints the URL and the container's logs and
fails), and appends `LIVEKIT_TESTKIT_WS_URL` to the file `$GITHUB_ENV` names, so `LiveKitTestkit::start()` reuses it
instead of launching a container. Each of the three ports (7880 signalling, 7881 ICE/TCP, 7882
ICE/UDP) is published on the same number inside and outside the container, because LiveKit embeds
its container ports in ICE candidates. `stop` is safe to run twice. The unit leg starts nothing.

Locally the script is the way in: `scripts/bazel-livekit.sh` — or `scripts/bazel-livekit.sh <label>`
for one suite — builds the `livekit` targets (`--config=livekit`, four tests at a time against the
one server) and cleans its server up. Bazel runs the script's Bazel through
`scripts/bazel-run.sh`'s empty environment, so the URL reaches the tests as an explicit
`--test_env`, never as an inherited variable.

The image is pinned in one file, `.config/livekit-server.image`, read by the script,
`./run-livekit-testkit-server` and (compiled in) the testkit. It is never `:master`. Changing it is
a one-line edit.

The `tddy-livekit-rpc-web` check starts no shared server: its Cypress specs start their own container
through `cypress/support/livekitDockerTestkit.ts`, which still names `livekit/livekit-server:master`
rather than the pinned image. The check pulls that image in its own step (`Pull the LiveKit image`) before the component tests, because the `startEchoServer` task's 60s Cypress
timeout would otherwise also cover the pull on a fresh runner, and a slow pull failed both specs'
`before all` hooks.
`./run-livekit-testkit-server --stop` removes the local reusable server.

The LiveKit override of the `ci` profile in `.config/nextest.toml` still carries a `slow-timeout` with
`terminate-after`; no nextest leg runs the LiveKit set any more, and the override waits there for one
that does again.

## Flaky tests

The LiveKit tests used to run one at a time in a `docker` test-group, because each started its own
container on a port found by binding `:0` and releasing it, and two tests could race for the same
port. On CI that race is gone: the leg runs every LiveKit test against one shared server, each
in its own room, so the group was lifted and they run with nextest's default parallelism. Measured
on the JUnit (`scripts/ci-e2e-timing.ts junit`): the 168 LiveKit tests ran in a ~105 s window instead
of a 328 s serial one, at about 4× parallelism on the runner's four vCPUs — CPU is the limit, not the
server. Under Bazel the `livekit` config keeps the same width (`--local_test_jobs=4`,
`--test-threads=1`). A local
cargo run without `LIVEKIT_TESTKIT_WS_URL` still starts a container per test and can still lose
that race; `./run-livekit-testkit-server` avoids it.

The `ci` profile retries up to twice with exponential backoff. Retried tests are reported as
**flaky**, not silently passed, so the signal survives. They were added for the port race, which is
gone, and are kept for a different reason: the profile also runs the `Rust tests` leg, and the
suite still has known load-sensitive tests (the concurrency entries in `docs/dev/todo/`, and the
`FIXME(flaky)` in `session_agent_remote_acceptance`). With the LiveKit tests in parallel, three e2e
runs (1140 test executions) needed no retry at all. Lower or remove them once those are fixed — a
`flaky` line in a run's final status is the thing to read first.

The `Bazel` check never retries ([Bazel check](#bazel-check)): a flaky test is red there until its race
is fixed, and `scripts/bazel-ci.test.ts` keeps `--flaky_test_attempts` and `flaky =` out of the build.
Developer runs, cargo or Bazel, do not retry either.

Parallel runs exposed two tests that had only ever passed because they ran alone, both fixed in their
own packages: `session_agent_remote_acceptance` used one fixed session id, so concurrent fleets met in
one `session-{id}` room under identical daemon identities and evicted each other; and
`stdio_remote_control_acceptance` probed its gRPC port on `127.0.0.1` while `tddy-coder` binds
`0.0.0.0`, which on Linux a LiveKit client's WebRTC TCP candidate on another address can already
hold. **Anything a LiveKit test names on the shared server — a room, a session id that becomes a
room — must be unique per process**, not just per test inside one process: `#[serial]` orders only
the tests of one binary.

## Master builds release

Since #snapshot 2/4, a push to (or a manual dispatch on) `master` builds and
tests the **release** profile: the build gate decides the profile once —
`scripts/ci-profile.sh`, unit-tested by `scripts/ci-profile.test.ts` — and
exposes it as its `profile` output (`debug` | `release`, also the `target/`
subdirectory the profile builds into). Every job that compiles Rust reads
`needs.gate.outputs.profile` and derives its cargo or Bazel flags from it; a
release run keeps **no cargo cache** — no restore, no save — and only its final
binaries leave the jobs:

- `Rust build` and `Rust build (arm64)` run
  `scripts/bazel-bins.sh --profile release` (`bazel build -c opt`) over the
  `release`, `dist` and `fixtures` sets, stage the fixture and deployment sets
  from `target/release`, and upload the set the release pipeline
  hands on as `tddy-release-x86_64-unknown-linux-gnu` /
  `tddy-release-aarch64-unknown-linux-gnu` (1-day artifacts). The staged set is
  exactly what `./install` ships plus `tddy-supervisor`, read from install's
  `INSTALLED_BINARIES` by `scripts/stage-release-set.sh` (its own tests,
  `scripts/stage-release-set.test.ts`) — the list is never restated in a
  workflow.
- `Rust e2e tests` and `Rust LiveKit e2e tests` build their test
  targets with `--cargo-profile release`; the fixture binaries they exec are the
  release builds from `Rust build`. `Rust tests` (the unit shards) is the one
  exception: it always builds **debug**, on master too — each shard used to
  recompile the whole shared dependency graph optimized, uncached, which made
  a master run take hours for coverage the e2e legs already give the release
  binaries. Its fixtures are the same `Rust build` binaries, installed into
  `target/debug`.
- The web shards build their `tddy-coder` / `echo_server` fixtures with
  `scripts/bazel-bins.sh --profile release` and point the suites at them through
  `TDDY_WORKSPACE_BIN_DIR`.

Master still keeps the debug caches pull requests restore warm: two
**check-less `Cache feed` jobs** (`Cache feed (build)`, `Cache feed (build
arm64)`) compile the debug workspace — the same commands the release jobs
replaced — and save the same `build` and `build-arm64` keys a PR restores.
`Rust build` builds with Bazel now, so nothing restores those two keys; the
feeds go when cargo does.
The `test-shard-<i>` keys need no feed: the unit shards build debug on master
themselves and write them. The feeds run only on release runs, save only on
`master`, and are not required checks: a failure there is visible in the
run but blocks nothing.

A PR run is unchanged: `profile=debug`, cargo caches restored and — for the
`lint` key on master's lint job — written as before. The workflow-structure
properties above are pinned by `scripts/master-release-ci.test.ts`, which reads
the workflows as data (`Bun.YAML`). The real proof of a release run is master's
own run after merge; this gate's PR runs only prove the debug path did not
change.

### Running the release jobs from a branch

Some code runs only with the release profile, which only `master` gets: the
release build of `Rust build`, `Rust build (arm64)` and the web shards, and the
snapshot package jobs, the snapshot desktop jobs and the two cache feeds. A pull
request cannot see that it broke one. A manual run of `ci.yml` or `web.yml`
takes a `profile` input (`scripts/ci-profile.sh` reads it, on a dispatch only;
anything but `debug` or `release` fails the gate):

```
gh workflow run web.yml --ref <branch> -f profile=release
gh workflow run ci.yml  --ref <branch> -f profile=release
```

**Web first.** The desktop jobs embed the web bundle of the latest manual `Web`
run of the same commit, and only a release run of `Web` uploads one. The pull
request's own `Web` run is not looked at, so the PR may be marked ready before or
after.

The run publishes nothing: `snapshot.yml` publishes pushes to `master` only. The
cache feeds run too, and save nothing off `master`. A `ci.yml` run that asks for
a profile has a concurrency group of its own, so it and the pull request's run
do not cancel each other.

A dispatch builds the branch head, not the merge with `master`: whatever the
release build needs from `master` has to be in the branch.

## Snapshot release

After every push to `master` whose CI and Web runs both finished green, GitHub
carries a **pre-release tagged `snapshot`** — the rolling build of the newest
green master commit (`.github/workflows/snapshot.yml`, #snapshot 3/4). Its
assets have stable names, so the download URLs never change:

```
gh release download snapshot
# or, per asset:
https://github.com/uppin/tddy-coder/releases/download/snapshot/<asset>
```

Assets: `tddy-snapshot-x86_64-unknown-linux-gnu.tar.gz` and
`tddy-snapshot-aarch64-unknown-linux-gnu.tar.gz` (every binary `./install`
ships plus `tddy-supervisor`, `install` itself, the two config templates, the
AppArmor profile, and `examples/echo_server` — the example the web-side suites
exec, which a web-only PR's shards stage from this tarball), `tddy-snapshot-amd64.deb` and `tddy-snapshot-arm64.deb`
(built by `scripts/package-deb.sh`, the same script `publish.sh` calls),
`tddy-desktop-snapshot-amd64.deb`, `tddy-desktop-snapshot-x86_64.AppImage`,
`tddy-desktop-snapshot-arm64.deb` and `tddy-desktop-snapshot-aarch64.AppImage`
(the Linux desktop app, #snapshot 4/4), `tddy-web-snapshot.tar.gz`, and
`SHA256SUMS` over all of them. Asset names
never contain the commit; the CLI `.deb`'s *package version*
(`<crate version>~snapshot.<UTC yyyymmddHHMM>.<sha7>`) does, so apt orders
snapshots by build time and below the release they precede.

**What is checked before a publish.** CI's `Snapshot package (<triple>)` jobs
run on release runs only, without nix: they download the platform's
`tddy-release-<triple>` and check it with `scripts/check-portable-binary.sh
--glibc-max 2.31` (`readelf`; nothing is rewritten): the system's loader, no
RPATH or RUNPATH, no library named by path, and no glibc symbol newer than the
Bullseye sysroot's. The check prints the **glibc floor** — the highest
`GLIBC_x.y` symbol version any shipped binary requires. The jobs then build the
tarball (restoring mode 755, which the artifact download drops) and smoke-run
every binary **out of the tarball** on stock `ubuntu:22.04` and `ubuntu:24.04`.
The smoke proves the loader and every shared library resolve; a binary that is
not executable (exit 126), cannot start (127) or dies by a signal (128 and
above) fails the run and nothing is published; `tddy-remote-git-repo` alone may
answer 128, its own exit for a request that is not git's. (It does not require `--version` to exit 0:
`tddy-askpass` refuses any non-askpass prompt and `tddy-git-clone` any
non-clone command line, both by design.) The jobs take `bun` from
`oven-sh/setup-bun` and `readelf`, `dpkg-deb`, `node`, `curl` and `tar` from the
runner image.
The Web workflow hands its bundle on as `tddy-web-dist`, release runs only.

CI's `Snapshot desktop (<triple>)` jobs run on release runs too, one per
platform on `ubuntu-22.04` / `ubuntu-22.04-arm`: the desktop app links
WebKitGTK/GTK, so it builds **outside the nix shell** with apt's
`libwebkit2gtk-4.1-dev` — the `.deb` then depends on the distro's own
`libwebkit2gtk-4.1-0` and the AppImage bundles a coherent Ubuntu 22.04 stack,
which a nix-linked build could not guarantee (a nix-linked app would need the
host's WebKitGTK to match nix's ABI). The glibc floor of the desktop assets is
22.04's 2.35. rustup's stable is the dev shell's toolchain
(`flake.nix` pins `rust-bin.stable.latest`), LiveKit's prebuilt libwebrtc comes
from the same Actions cache the other jobs use, and the embedded dashboard is
the Web workflow's `tddy-web-dist` artifact for the same commit — the job waits
for that run and downloads it, so the app carries the bundle the publisher
ships rather than a rebuild. `./release --desktop --installers` makes the
bundling call `tauri build --bundles deb,appimage` used to; the bundles are renamed to the
stable names and uploaded as one 1-day artifact per platform.

The publisher runs once CI *or* Web completes on master (runs are serialised;
the second trigger's decision is a deliberate no-op). It refuses to publish a
pull request, a fork, a non-master ref, a run whose checks did not all
conclude `success` — the ruleset's required set (§ Making the checks required)
plus `Snapshot package (<triple>)` and `Snapshot desktop (<triple>)` per
platform — and it never moves `snapshot`
backwards: if the current snapshot's commit is not an ancestor of this one, or
the snapshot already points at this commit, it does nothing. Every refusal
reason is pinned by `scripts/snapshot-release.test.ts`. Publishing edits the
release in place and force-moves the tag — the release is never deleted — and
deletes assets the new snapshot no longer produces. Only this job holds
`contents: write`; the workflow default is `contents: read`.

**Rehearsing:** run the publisher by hand with `dry_run` (the default) — it
computes the decision, downloads the artifacts, writes `SHA256SUMS` and the
release notes into the run summary and uploads nothing. Dispatch it with
`dry_run=false` to publish the latest green master push runs without waiting
for a new push. macOS is not built or shipped yet (follow-up).

## Snapshot-only worktree mode

The same binaries a web-only PR runs on are available locally:
`./snapshot-mode on` switches **this worktree** to CI snapshot binaries only, so
frontend-only work never compiles Rust
(`./snapshot-mode`, `scripts/snapshot-mode.ts`, #snapshot-only 1/3).

- **`on`** fetches the newest green-master snapshot (the § Snapshot release
  above), verifies its `SHA256SUMS`, and stages it into the per-host cache
  `~/.cache/tddy/snapshots/<sha>/` — the same layout the web shards stage, so
  the cache dir serves as `TDDY_WORKSPACE_BIN_DIR` and as the daemon's sibling
  directory without copying anything into `target/`. It then records the SHA in
  the gitignored `.tddy/snapshot-mode` and writes the cargo and Bazel wrappers in
  `.tddy/snapshot-mode-bin/`. `--refresh` re-downloads; caching is
  otherwise explicit and never refreshed behind the worktree's back.
- **`off`** removes the marker and the wrappers — builds work normally again,
  with no residue in `target/`.
- **`status`** says which mode the worktree is in.
- **`build-local`** `./release`s the snapshot set (the installed binaries, the
  supervisor, `examples/echo_server`) into the cache keyed by the commit SHA and
  says how to switch on from it. An explicit decision — the agent's, or its
  orchestrator's, recorded in the PR's `## Decisions` (see
  [AGENTS.md § Decisions](../../../AGENTS.md#decisions--no-operator-approval-gates))
  — never run automatically.

While the marker exists, every Rust build path refuses with:

```
snapshot-only mode: Rust builds are disabled in this worktree (snapshot <sha>). Run ./snapshot-mode off to build Rust.
```

`./dev` refuses a `cargo` or `bazel` command directly and puts the wrappers first on
PATH inside the shell (a prepend done outside `nix develop -c` would be buried by
the dev shell's own PATH). The scripts run Bazel with a `PATH` of their own, so
`scripts/bazel-run.sh` and `scripts/bazel-acceptance.sh` refuse for themselves:
`./test`, `./verify` and `./release` refuse whole; `./web-dev --build` refuses,
and `./web-dev` / `./desktop-dev` skip their Bazel build and resolve the daemon
and its siblings from `TDDY_WORKSPACE_BIN_DIR`. `./run-index-daemon` refuses
unless `TDDY_INDEX_DAEMON_BIN` names a built daemon. The web test path in
snapshot mode is `./dev bun test …`.

**Where no snapshot can serve the worktree, `on` exits 2 and switches nothing
on** — no fallback, never a silent Rust build: on macOS (no CI snapshot asset is
published for darwin), and on a stack base whose Rust changes no master snapshot
contains. Both print the same ask — `Run ./snapshot-mode build-local to build
the snapshot set with ./release into the local cache, or decline to stay in full
mode.` — and the operator decides. On darwin a populated local cache is then
used exactly like a CI snapshot.

**Skew.** A snapshot newer than the worktree's base warns (master simply moved
on); proto or generated-code drift between the worktree and the snapshot fails —
binaries that speak a different protocol are never used. The decisions live in
`scripts/snapshot-mode.ts` (unit-pinned) mirrored by the shell library
(`./snapshot-mode`'s sourced half, e2e-pinned); the two cannot drift apart
because the unit suite cross-checks them.

## Caching and the 10 GB budget

GitHub gives the repo 10 GB of Actions cache, evicted LRU. Three things compete
for it, so:

- The nix store is cached by `nix-community/cache-nix-action`, keyed on
  `flake.nix` + `flake.lock`, capped at 5 GB. **`Rust build` is the only job
  that writes it**; the other x86_64 jobs restore with `save: false`. **The arm64
  jobs keep no nix cache** and substitute the dev shell from the binary caches: a
  store of their own was a second ~1.5 GB entry, and it was evicting the test
  shards' cargo caches. All four jobs
  need the identical devShell closure, so letting several of them save the same
  key just means they race for it — and the loser does not fail, it does the
  whole job first (garbage-collect the store, tar all of `/nix`) and only then
  discovers the key is taken. One writer avoids that work entirely, since the
  action's garbage collection only runs on the save path.
- `purge` is deliberately unset. GitHub already evicts caches LRU past the
  budget and drops entries untouched for 7 days, so purging is a racier version
  of what the platform does for free.
- `Rust build`, `Rust build (arm64)` and the web shards build with Bazel. They restore the Bazel cache below
  through `.github/actions/bazel-setup` and save nothing.
- Cargo artifacts are cached by `Swatinem/rust-cache` under separate keys —
  `lint`, `test-shard-<i>`, `build`, `build-arm64`. They cannot share one:
  clippy, `cargo test` and `cargo build` produce different artifacts for the
  same crate, so a shared key would have each job evicting the others' work.
  These keys are the main pressure on the 10 GB budget. **The lint key caches
  the registry only (`cache-targets: false`)**: on 2026-12-06 the budget was
  over by a few GB, and an evicted `test-shard-2` key made that shard rebuild the
  whole dependency graph, once per window — 41 minutes against 16–24 for the
  shards that restored their keys.
- **Only pushes to `master` write the cargo caches — through the cache-feed
  jobs.** PRs read master's copy. Otherwise every branch evicts every other
  branch and nothing stays warm. On master the checked jobs build release and
  keep no cargo cache at all; the check-less `Cache feed` jobs (see [Master
  builds release](#master-builds-release)) compile the same debug work the
  release jobs replaced and save the keys a PR restores.

A PR that changes `Cargo.lock` or `flake.lock` therefore pays a cold build once,
and master repopulates the cache on merge.

**The Bazel cache** (`bazel.yml`, Ubuntu 24.04 x86_64) follows the same rule and adds a retention of its own, because
each entry is a multi-GB tarball that would otherwise pile up and evict the cargo keys. It caches downloads only, not
build outputs:

| | |
|---|---|
| Key | `bazel-v1-<os>-<arch>-<ImageOS>-<hash of MODULE.bazel, .bazelversion, .bazelrc, Cargo.lock>-<run id>` (e.g. `bazel-v1-Linux-X64-ubuntu24-…`; the C/C++ toolchain is Bazel's, pinned by checksum in the hashed `MODULE.bazel`, #1369); restored by that prefix without the run id, then by `bazel-v1-<os>-<arch>-<ImageOS>-` |
| Holds | Bazel's `--repository_cache` only (downloads: `--config=ci` turns the repo contents cache off). No `--disk_cache`: `--config=ci` turns it off, since a second copy of every output does not fit the runner, the 4 GB ceiling is below a full build's working set, and Bazel 9.3.3 writes a disk cache even under `--noremote_upload_local_results`, so a PR cannot read one without filling it |
| Writer | the `Bazel cache` job on a push to `master` only (`actions/cache/save`); it builds nothing and fetches what every target needs (`bazel build --nobuild //...`), since a shard reads only its own share. Every other job, on pull requests and dispatches too, restores (`actions/cache/restore`) and never saves, so no PR entry competes for the budget |
| Trim | a marker is written before the fetch; afterwards `scripts/bazel-cache.ts prune` deletes every repository-cache file older than it — what the fetch neither read nor wrote. A repository-cache hit bumps the download it reads (measured, skill lesson 83), so nothing a later run needs is lost. A failed fetch saves nothing and the previous entry stays |
| Ceiling | `BAZEL_CACHE_MAX_GB` (4), counting the trimmed repository cache; above it the save is skipped with a warning naming the size |
| Retention | after a save, the `Bazel cache retention` job — the only job with `actions: write` — runs `scripts/bazel-cache.ts retention`: of the `master` entries with this os/arch/image prefix it keeps the newest, and it deletes any `bazel-` entry on another ref. Nothing outside `bazel-` is touched |
| GitHub's own rules | an entry unread for 7 days is removed (a quiet `master` cools the cache; the next push rebuilds it); past the repository limit GitHub evicts by last access |

Steady state is one entry per os/arch of at most 4 GB — inside a budget that was already over 10 GB on 2026-12-06, so it
still pushes the least recently read cargo keys out. The operator chose (2026-12-25) to keep the 4 GB ceiling and the
10 GB limit, accepting that LRU eviction may drop some cargo keys; raising the limit is a repository-admin setting (usage
beyond 10 GB is billed).

Runners guarantee only ~14 GB of disk, so each Rust job deletes the preinstalled
dotnet/android/ghc toolchains first, and CI builds carry **no debuginfo**
(`CARGO_PROFILE_DEV_DEBUG` / `CARGO_PROFILE_TEST_DEBUG` = `false`, which also has
Cargo strip the toolchain's own). A failing test still reports its `file:line` —
panic and assertion locations are compiled in, not read from debuginfo — but the
frames of a backtrace lose their line numbers; reproduce locally, where
`Cargo.toml` keeps `line-tables-only`, when you need them.

### Prebuilt libwebrtc

`webrtc-sys` links LiveKit's prebuilt libwebrtc (~150 MB per architecture), which its build script
downloads from LiveKit's GitHub release on every cold build — and that host answers 504 for minutes
at a time. Every job that compiles the workspace with cargo first runs `.github/actions/webrtc-prebuilt`
(Bazel pins the same archive itself, in `bazel/libwebrtc.bzl`): it
restores `~/.cache/livekit-webrtc/<tag>/<triple>` from the Actions cache (key
`webrtc-<tag>-<triple>`, `linux-x64-release` or `linux-arm64-release`), and only on a miss downloads
it through the **release-asset API** (`gh api …/releases/assets/<id>`, with the job's token) — not the
`github.com/…/releases/download` URL, whose redirect has answered 504 for hours while the API served
the same file — checks it against the sha256 the release publishes, and unpacks it, with bounded retries, and exports `LK_CUSTOM_WEBRTC` so the build script uses that directory
instead of downloading. A download that still fails after the retries fails the job by name; there is
no other source. The tag is the one `webrtc-sys-build` hard-codes; `scripts/webrtc-prebuilt.test.ts`
fails when `Cargo.lock` locks a different `webrtc-sys-build` than the action pins.

## Making the checks required

CI reports status but does not block merges until a ruleset says so. The
`master` ruleset requires these contexts:

- `Rust lint`
- `Rust tests`
- `Rust build`
- `Web build`, `Web lint`, `Web tests shard 1/3`, `Web tests shard 2/3`, `Web tests shard 3/3` ([Web checks](#web-checks))

`Storybook build` is not required, and neither is `Bazel` ([Bazel check](#bazel-check)): cargo is the build of
record.

Do **not** add `VM boot control` or `Cloudinit VM boot` to that list yet — they
are still being proven out, and a required check that flakes on QEMU would block
every merge.

`Generated code` is **green as of this change, and is a candidate to become
required.** It was red the moment it was added, on inherited drift no PR
introduced: `packages/tddy-rust-typescript-tests/gen` was a subset frozen at some
past point — 19 files the protos generate had never been committed and four more
were stale, `connection_pb.ts` among them — and `codex_oauth_pb.ts` had outlived
the `.proto` that produced it in two packages. Both were settled here rather than
excluded: the stale directories were regenerated through this script's own `write`
mode, and the two orphans deleted. `packages/tddy-web/src/gen/sandbox_pb.ts` was
the find that justified the gate — `sandbox.proto` gained `in_jail_tool_request`
and `in_jail_tool_response` and the committed TypeScript predated them, silently.
Adding it to the ruleset above is a separate, admin-only step.

Creating it needs **repository admin**, so it lives here as a command rather
than as a file the repo can apply itself:

```bash
gh api -X POST repos/uppin/tddy-coder/rulesets --input - <<'JSON'
{
  "name": "master",
  "target": "branch",
  "enforcement": "active",
  "conditions": { "ref_name": { "include": ["~DEFAULT_BRANCH"], "exclude": [] } },
  "rules": [
    {
      "type": "required_status_checks",
      "parameters": {
        "strict_required_status_checks_policy": false,
        "do_not_enforce_on_create": false,
        "required_status_checks": [
          { "context": "Rust lint" },
          { "context": "Rust build" },
          { "context": "Rust tests" },
          { "context": "Web build" },
          { "context": "Web lint" },
          { "context": "Web tests shard 1/3" },
          { "context": "Web tests shard 2/3" },
          { "context": "Web tests shard 3/3" }
        ]
      }
    }
  ]
}
JSON
```

`strict_required_status_checks_policy` is deliberately **false**. Strict mode
demands every PR be up to date with `master` before it merges, which on a
15-minute test job means a queue of two PRs re-runs CI on the second one every
time the first lands.

Note that the ruleset applies to **direct pushes to `master`** as well, not just
to PRs: a pushed commit has no check runs yet, so the push is rejected and every
change has to arrive through a PR. That is the intended state.

Resist adding a bypass actor for the **admin role** as an escape hatch. Beyond
reopening the hole, it can break `#automerge` outright: if the PR author's own
role may bypass the required checks, GitHub can consider that PR already clean
and refuse to arm auto-merge on it. The ruleset has **no** bypass actors;
`#forcemerge` works without one — see the next section.

## Draft PRs

A draft PR does not build. Both `ci.yml` and `vm-tests.yml` start with a `gate` job
(`.github/workflows/build-gate.yml`), and every other job waits on its answer:

| Run | Builds? |
|-----|---------|
| push to `master`, manual `workflow_dispatch` | yes |
| PR ready for review | yes |
| PR marked ready (`ready_for_review`) | yes — the draft's first build |
| draft PR | **no** — unless it carries a `#forcebuild` comment |

To build a draft without marking it ready:

```bash
gh pr comment <N> --body '#forcebuild'
```

`.github/workflows/forcebuild.yml` picks the comment up, checks the commenter's permission (same
`write` bar as [Automerge](#automerge)), dispatches `ci.yml` and `vm-tests.yml` on the PR's head
branch and reacts 🚀 (😕 on failure). The dispatched runs' check runs attach to the head commit, where
`scripts/ci-status.sh` counts their tests. GitHub does **not** list them among the PR's own checks: a commit
whose dispatched CI run passed had none of its checks in the PR's rollup. Read the runs themselves
(`gh run list --branch <branch> --event workflow_dispatch`).

**The comment is sticky.** While it is on the PR, the gate lets every later push to the draft build
too — so a stack's milestone pushes keep getting CI once one `#forcebuild` is in. Delete the comment
to go back to skipping. Commenting again re-dispatches a build of the current head.

The gate asks the API whether the PR is a draft **when it runs**, not what the event payload said
when the event was created. Events are not delivered in order, so the `synchronize` event of a push
made while the PR was still a draft can arrive after the `ready_for_review` event that followed it;
trusting its payload skipped the build, and — the two runs share a concurrency group — cancelled the
run that was building the ready PR. A PR that is ready therefore builds on every commit, whatever
order its events arrive in.

What to know when reading a draft's checks:

- **A gated draft's checks report *skipped*, and skipped is not green.** GitHub counts a skipped
  required check as satisfied, so `gh pr checks` and the rollup look clean on a draft that never
  built. `scripts/ci-status.sh` prints a warning when the PR is a draft with no `#forcebuild`
  comment. Nothing merges past this — a draft cannot be merged — but an agent that reads "no
  failures" as green would be wrong.
- **A forced build runs the head commit, not the merge commit.** `pull_request` runs build the head
  merged into its base; a `workflow_dispatch` on the branch builds the branch as it is. Behind its
  base, a forced build can pass where the ready-for-review build later fails.
- **The dispatch runs the branch's own `ci.yml`.** A branch cut before this gate existed has no
  `gate` job in its copy, so a forced build there also runs `Rust compile timings` — which is
  otherwise skipped for a bot-sent dispatch. Rebase it to get the current workflow.
- **Forks cannot be force-built** — a dispatch needs a branch in this repo. Mark the PR ready.

The same [`issue_comment` trap](#two-traps-in-the-implementation) as automerge applies:
`forcebuild.yml` runs from `master`, so changing it on a branch changes nothing until it merges.

## Automerge

Three comment triggers, handled by `.github/workflows/automerge.yml`:

| Comment | Effect | Reaction |
|---------|--------|----------|
| `#automerge` | Merge — squashed — as soon as the four required checks pass | 🚀 |
| `#automerge-cancel` | Disarm it again | 👀 |
| `#forcemerge` | Merge **now**, past red or still-running checks | 🎉 |

**Use it on a standalone PR whose base is `master`, and nowhere else.** It cannot land a PR
that is a member of a registered `gh stack` — see
[Registered stacks: `#automerge` does not apply](#registered-stacks-automerge-does-not-apply)
below. A stack lands with `gh stack merge`.

A request that fails gets 😕. Only commenters with `write`, `maintain` or
`admin` are obeyed; the workflow asks the API for the actual permission level
rather than trusting the comment's `author_association`, which reports `MEMBER`
for any org member regardless of whether they can touch this repo. An
unauthorised comment gets **no** reaction at all — the run fails silently rather
than confirming to a stranger that the trigger exists.

`#forcemerge` is held to the same `write` bar rather than a higher one on
purpose. The repo is owned by a different account than the people working in it,
so an admin-only force merge would be usable by nobody. It leaves a trace that
outlives the run log: once the merge has gone through, the workflow comments on the PR
naming who asked, linking their comment, and quoting the full check state read just
before the merge. A force merge that fails posts a ❌ comment with the API's error
instead, so an open PR never carries a "Force-merged" claim.

**How `#forcemerge` gets past the required checks without a bypass actor.** The
ruleset requires each check *from the GitHub Actions app* (`integration_id: 15368`),
and `GITHUB_TOKEN` acts as that app. So, with `checks: write`, the force path reads
the base branch's required checks (`gh api repos/<repo>/rules/branches/<base>`), and
for each one whose latest run on the head is not `success` it posts a completed run
of the same name titled *"Forced by @actor via #forcemerge"*, whose summary links the
comment and names the conclusion it replaces. That run is the latest of its name,
which is what the ruleset reads, and the merge is then an ordinary squash. Nothing is
built for those checks — the run says so — and the PR comment lists which checks were
completed as forced.

### What it depends on

- **`Allow auto-merge` on the repo.**
  `gh api -X PATCH repos/uppin/tddy-coder -F allow_auto_merge=true` (admin only).
- **Required status checks on `master`** — the ruleset above. Native auto-merge
  is a queue for a *blocked* PR, not a merge button: with nothing required, a PR
  is mergeable the moment it opens and the API rejects the request with
  *"Pull request is in clean status"*. The ruleset is the mechanism, not
  decoration.
- **`checks: write` for the workflow token**, for `#forcemerge` only — to post the
  forced check runs described above. No ruleset change and no admin step: the
  ruleset's `bypass_actors` stays empty.

  The cost is worth stating: any workflow with `checks: write` could complete a
  required check the same way. What makes that acceptable is that a workflow can
  only be changed through a PR, and a forced run is labelled as one on the PR.

### Two traps in the implementation

**`issue_comment` workflows always run from the default branch.** Editing this
workflow on a branch changes nothing until it is on `master`; the version that
runs for a PR's comments is master's, not the PR's. That is also what makes the
trigger safe on a public repo — a fork cannot alter what it executes. The
corollary is that the PR introducing a change to it cannot test that change, and
has to be merged by hand.

**`#automerge` asks the checks API, not `mergeStateStatus`.** It has to decide
between merging now and queueing, because queueing a PR with nothing left to
wait for is an error rather than a no-op. The obvious source for that decision is
`mergeStateStatus` — and it is the wrong one, because that field answers "is this
blocked *for you*", and if the token's answer ever stopped being the ruleset's
(a bypass actor, for instance), `#automerge` would quietly become `#forcemerge`.
So the workflow runs `gh pr checks --required`,
which reports the checks themselves: exit 0 when every required one has passed,
non-zero while any is pending or failing. It correctly reads requirements from
the ruleset and excludes the VM checks.

The merge itself uses the repo's squash defaults (`COMMIT_OR_PR_TITLE` /
`COMMIT_MESSAGES`), which is what produces the `... (#406)` subjects in
`git log`.

### Registered stacks: `#automerge` does not apply

**Measured 2026-12-25/26** on throwaway PRs against a scratch base branch (never `master`), `gh`
stack extension v0.3.0. Three tiny PRs A → B → C were registered with
`gh stack link --base <scratch-base> A B C`, then:

| Attempt | Outcome |
|---|---|
| `#automerge` on the **middle** PR (B) | Workflow run failed, reaction 😕, PR still open, nothing armed. [Run 51861550682](https://github.com/uppin/tddy-coder/actions/runs/51861550682) |
| `#automerge` on the **bottom** PR (A) | The same: failed, 😕, nothing merged, stack intact. [Run 51861900043](https://github.com/uppin/tddy-coder/actions/runs/51861900043) |
| `gh pr merge A --squash` and `gh pr merge A --squash --auto`, by hand | The same error, so it is not the workflow |
| `gh stack merge A --yes --squash` | **Merged A** into the base (its own squash commit); GitHub retargeted B onto the base and rewrote B's head SHA |
| `gh stack merge --yes --squash` on what was left (B, C) | **Merged B and C**, one squash commit each, in order; the stack closed |

The error in every refused case is GitHub's, raised by the `mergePullRequest` GraphQL mutation that
`gh pr merge` (and so `automerge.yml`) uses:

```
GraphQL: This pull request is part of a stack and must be merged using the asynchronous merge REST API.
```

So **for a registered stack member, `#automerge` is a no-op that ends in 😕** — bottom, middle or top.
It does not merge the PR into its parent's branch (the old `pr-stack` worry), and it does not arm
anything; it simply fails. The rule is therefore:

| PR | Lands with |
|---|---|
| Standalone, base `master` (not in any registered stack) | `#automerge` (or `gh pr merge --squash`) |
| Member of a registered stack | `gh stack merge [<PR#>] --yes --squash` — run it from the **orchestrator/operator**, never a worker. `<PR#>` merges everything from the bottom up to and including that PR, atomically (all or nothing); no argument merges the whole stack |

What `gh stack merge` changes about the old per-PR loop:

- **Contiguous from the bottom only.** A mid-stack PR cannot be merged on its own; `gh stack merge <N>`
  takes everything below `<N>` with it. Drafts are refused (`pull request #N is a draft; mark it
  ready for review before merging`) — and PRs that `gh stack link` itself creates are **drafts**, so
  mark them ready first.
- **Still a member after its parents land.** With A merged and B the only open PR (already retargeted
  to the base), the stack stayed open and `#automerge` on B still failed with the same error
  ([run 51862908038](https://github.com/uppin/tddy-coder/actions/runs/51862908038)). Only `gh stack merge`
  lands it.
- **No repoint.** Merging A retargeted B to the base on its own, and GitHub rewrote B's head
  commit. `/repoint` is for the old chain-of-base-branches model; do not run it on a registered stack.
- **Requirements still apply.** GitHub evaluates the ruleset when the merge runs, and
  `gh stack merge` has no bypass (its own help: *"Bypassing merge requirements is not supported for
  stacks"*), so on `master` every PR in the merged group needs the required checks green first.
  Wait with `scripts/ci-status.sh --watch <PR>`; there is no `--auto` here (below).
- **One squash commit per PR.** The probe's base received three commits, one per PR, not one for the
  group.
- **Merge queues** are supported by GitHub for stacks: a base that uses one gets the stack added to
  the queue instead of merged directly (`gh stack merge --help`). This repo's `master` has no merge
  queue.

**What this probe could not test, and why it matters.** The scratch base carried no required
checks, so `automerge.yml` always took its `gh pr merge --squash --auto` branch (`gh pr checks
--required` exits non-zero when nothing is required). The branch it takes on `master` when the
required checks are already green is `gh pr merge --squash` — measured above to fail with the same
error — and when they are still pending it is the same `--auto`, which also failed in the probe
for a stack member. Whether `--auto` against a *blocked* stack PR on `master` fails the same way
(it is a different GraphQL mutation internally) was **not** exercised, because forcing it needs a
ruleset on the scratch base and the probe did not change repository settings. GitHub's own
position: its [GA changelog](https://github.blog/changelog/2026-10-06-stacked-pull-requests-generally-available)
says "auto-merge for stacks" is *rolling out over the next few weeks* as a **native GitHub
feature that selects a group of PRs**, which is not what `gh pr merge --auto` does. Until a probe
on a real stack with pending required checks shows otherwise, treat native auto-merge as
unavailable for stack members and wait for the checks yourself.

GitHub documents the API side: *"If you merge via the API and want to use stacked pull
requests, you'll need to use the asynchronous merge API for stacks"* ([Merging stacked pull
requests](https://docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/merging-stacked-pull-requests)).
Making `automerge.yml` call that endpoint for stack members would be a code change to the
workflow, and is **not** done here.

## Forks

`GITHUB_TOKEN` is read-only for PRs from forks, so the check runs that carry test
counts cannot be created there. The jobs still run and still pass or fail; only
the annotated test report is missing. If external contributions become common,
move the reporting step into a `workflow_run` follow-up workflow.
