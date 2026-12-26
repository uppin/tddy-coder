# 2026-12-26 — Drop cargo and the dual API builds once every Rust build is on Bazel

**Category:** Deferred from `#bazel-only-rust`
**Source:** `/plan-streak` for `#bazel-only-rust`, operator decision of 2026-12-26: "Cargo dropped and bazel the only thing that builds rust"

## Why these two are not open pull requests yet

`#bazel-only-rust` is 16 nodes. Nodes 1 to 14 each move one use of cargo to Bazel and land independently. These last two need all
fourteen on `master`: the guard in 15 fails while any workflow or script still builds with cargo, and a branch cannot
contain ten unrelated pull requests at once. Stacking them would make every independent node wait for the one below it.

**What releases them:** nodes 1 to 14 have merged. Check with
`gh pr list --state all --search '"#bazel-only-rust" in:title'`. Then cut 15 from `master` and 16 from 15's branch, and register the two as
a stack.

## What a push to master runs, and which PR moves it to Bazel

| Job | Workflow | Moved by |
|---|---|---|
| Rust build, Rust build (arm64) | `ci.yml` | 1/16 release-build |
| Web tests: `tddy-coder` and the `echo_server` fixture | `web.yml` | 1/16 release-build |
| Rust lint | `ci.yml` | 6/16 rust-lint |
| Bazel, and its cache retention | `bazel.yml` | on Bazel already; 7/16 bazel-test-shards splits it |
| the three VM suites | `vm-tests.yml` | 10/16 vm-tests |
| Snapshot package, both architectures (master only) | `ci.yml` | 12/16 snapshot-packages |
| Rust LiveKit e2e tests | `ci.yml` | 13/16 livekit-tests |
| Snapshot desktop, both architectures (master only) | `ci.yml` | 14/16 desktop-bundle |
| Rust tests and its shards, the e2e archive, its shards and sum | `ci.yml` | 15/16 drop-cargo, onto the Bazel shards |
| Cache feed (build), Cache feed (build arm64) (master only) | `ci.yml` | 15/16 drop-cargo removes them; Bazel's cache is saved by `bazel.yml` |
| Publish snapshot | `snapshot.yml` | builds nothing; 15/16 updates the checks it waits for |
| Generated code, Web build, Web lint, Storybook build | `ci.yml`, `web.yml`, `storybook.yml` | build no Rust; 15/16 only drops the cargo cache step |

Not in the table: `Rust compile timings` runs by hand only, and 15/16 removes it.

The master-only jobs and the release build can be run from a branch before it lands: `web.yml` and then `ci.yml`,
each by hand with `profile=release` ([ci.md § Running the release jobs from a branch](../guides/ci.md#running-the-release-jobs-from-a-branch)).
Since 1/16 the cache feeds save only on `master`.

## 15/16 `feature/bazel-only-rust/drop-cargo`: make Bazel the only thing that builds Rust

Title: `build(ci,scripts): make Bazel the only thing that builds Rust (#bazel-only-rust 15/16)`. Complexity 5 — the required test check, workflows, the nix shell, AGENTS.md, guides and skills; a guard over all of them.

**Today.** AGENTS.md: "cargo stays the build of record". Nextest runs three unit shards, an archive build and six e2e shards. Three more cargo jobs have no check. The nix shell carries cargo-nextest, cargo-tauri and a stable Rust that is not the version Bazel pins.

**Target.** A test fails when a workflow or script builds Rust with cargo. The nix shell keeps only what editors and the engines need. AGENTS.md's gate table names Bazel commands. How to change a dependency by hand in `Cargo.lock`, or with Bazel's own cargo, is written down.

**Owns**

- `scripts/cargo-free.ts`: finds a cargo build in a workflow, a root script or a package script
- the `Rust tests` check moved onto the Bazel shards; nextest, its configs, filtersets and scripts removed
- removing `Rust compile timings`, both `Cache feed` jobs, the `webrtc-prebuilt` action and rust-cache
- the Rust entries of `flake.nix`
- the statement of policy in AGENTS.md, `ci.md`, `bazel.md` and the skills

**Does not touch**

- `Cargo.toml` and `Cargo.lock`: crate_universe reads them
- the product code that builds users' cargo projects
- the dual-API source code (single-api-build)

**Steps**

1. Implement the finder and run it; every hit is either removed here or a missed port to fix here.
2. Make `Rust tests` the sum of the Bazel shards, keeping the name the ruleset requires; remove the nextest jobs, `.config/nextest.toml`, the filtersets and `nextest-*.ts`, carrying the named skips over with their reasons; point `snapshot-release.ts` at what remains.
3. Delete the timing and cache-feed jobs, the action, and their pins in `master-release-ci`, `webrtc-prebuilt` and `ci-profile` tests; free the cargo cache budget for Bazel's.
4. Trim `flake.nix`; keep rust-analyzer and what `./dev` users need, at the version Bazel pins.
5. Rewrite AGENTS.md's verification table, commands and toolchain sections; then `ci.md`, `bazel.md`, `tech-stack.md` and `README.md`.
6. Update the commands and skills that quote cargo; retire `migration-to-bazel` as a playbook and keep its lessons as reference.
7. Document adding and upgrading a crate without a cargo build.
8. Close the cargo-only backlog entries.
9. After the merge, watch every workflow of that master commit to the end. A red job is fixed at once by a pull request off `master`, and the streak stays open until a master commit is green in all of them.

**Failing tests to write first**

- `scripts/cargo-free.test.ts`: a cargo build in a workflow step is found with its file and line; a cargo build behind ./dev or a variable assignment is found; a comment or a message that mentions cargo is not a build; reading Cargo.toml or Cargo.lock is not a build; no workflow, root script or package script of this repository builds Rust with cargo
- `scripts/bazel-policy-docs.test.ts`: AGENTS.md names no cargo build, test or lint command as a gate; no guide or skill calls cargo the build of record; the nix shell ships no cargo-nextest and no cargo-tauri
- `scripts/rust-tests-ci.test.ts`: Rust tests is the sum of the Bazel shards; no workflow runs nextest; no acceptance list excludes a test

**Accepted when**

- the guard passes on the repository and runs in CI
- a new contributor following AGENTS.md never runs a cargo build
- **Done criterion of the streak:** every workflow a push to `master` starts is green on Bazel alone, verified on the first master commit after this PR lands

**Decisions**

- `Cargo.toml` and `Cargo.lock` stay: crate_universe resolves from them, and editors read them.
- The guard checks how things are built, not the word cargo: the product still supports users' cargo workspaces.
- The required names stay and Bazel moves behind them, so no ruleset edit is needed.
- Green pull requests do not prove a green master: master also runs the release profile and six jobs of its own. So the streak ends on a master run, not on this PR's checks (operator, 2026-12-26).

**Backlog entries it closes or meets**

- [2026-10-04-confirm-compile-timings-summary-on-ci.md](2026-10-04-confirm-compile-timings-summary-on-ci.md): The job is deleted.
- [2026-11-28-bazel9-feasibility.md](2026-11-28-bazel9-feasibility.md): The operator's decision of 2026-12-26 answers it.
- [2026-08-01-cargo-test-workspace-has-7-pre-existing-failures-on-linux-not-3.md](2026-08-01-cargo-test-workspace-has-7-pre-existing-failures-on-linux-not-3.md): Check each named failure against Bazel's run before closing it.
- [2026-10-04-split-e2e-leg-compile-by-test-target.md](2026-10-04-split-e2e-leg-compile-by-test-target.md): The e2e leg it is about no longer exists.

## 16/16 `feature/bazel-only-rust/single-api-build`: drop the cargo half of the dual API builds

Title: `refactor(flat-deps): drop the cargo half of the dual API builds (#bazel-only-rust 16/16)`. Complexity 3 — 27 files in several crates, mechanical, no behaviour change.

**Today.** `mod _api_dispatch` and paired imports in 27 `.rs` files; `.bazelrc` sets the flag for every Rust target.

**Target.** Each file has the Bazel form only. The flag is gone, so an unknown-cfg warning would expose a leftover.

**Owns**

- removing every `cfg(tddy_bazel_api)` and `cfg(not(tddy_bazel_api))`
- removing the flag from `.bazelrc`
- the single-form pattern in `flat-dependencies.md`

**Does not touch**

- moving any type between a crate and its `:api`
- the `MAY_STAY` lock's rows

**Steps**

1. List the files again: the flat-dependencies stack keeps adding some.
2. Keep the Bazel branch and delete the other, one crate per commit.
3. Remove the flag and build and lint everything.
4. Rewrite the pattern in `flat-dependencies.md` and in the skill's lessons.

**Failing tests to write first**

- `scripts/single-api-build.test.ts`: no Rust source chooses between a cargo and a Bazel form of an API; Bazel sets no flag that names itself to Rust code; the flat-dependencies guide shows one form

**Accepted when**

- no source file mentions `tddy_bazel_api`
- no public path of any crate changes for its Bazel consumers

**Decisions**

- Its own node: 27 mechanical edits would bury drop-cargo's reviewable change.
