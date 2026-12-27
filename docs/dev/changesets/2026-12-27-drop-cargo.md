# 2026-12-27 — Bazel is the only thing that builds Rust (`#bazel-only-rust` 15/16)

**Type:** Architecture Change
**Branch:** `feature/bazel-only-rust/drop-cargo`
**Snapshot mode:** full (off)

## Summary

`.github/workflows/bazel.yml` is where the two required Rust checks live: its sum job is the check
`Rust tests` (the affected selection built and tested in four shards, plus the release build with
`-c opt`) and its lint job is the check `Rust lint` (`scripts/bazel-lint.sh`: clippy with
`-Dwarnings` and rustfmt over every Rust target). Both run on every ready pull request and on
`master`; `#forcebuild` on a draft dispatches `ci.yml`, `bazel.yml` and `vm-tests.yml`. The snapshot
publisher waits for CI, Web and Bazel. No workflow, action or root script of the
repository builds Rust with cargo; `scripts/cargo-free.ts` is the guard, and
`scripts/cargo-lock.ts` refuses a `Cargo.lock` that lags the manifests.

## Technical changes

- **`ci.yml` keeps these Rust jobs**: the gate, `Rust LiveKit e2e
  tests`, `Rust build` (x86_64 and arm64), the snapshot packaging and desktop jobs, and
  `Generated code` (which also runs the CI script tests). Gone: the three nextest shards, the e2e
  archive and its six shards, the coverage job, the `rust-fixture-bins` artifact, their caches,
  `.config/nextest.toml` and the two filtersets, `#forcebazel` and its workflow.
- **`scripts/cargo-free.ts`** reads the tracked workflows and actions, the root scripts, the shell
  and TypeScript scripts, the Dockerfiles and every package.json's scripts, and fails on one cargo
  build; tests and fixtures are left out, since they hold cargo commands as data. No file is
  excused by name.
- **`scripts/cargo-lock.ts`** prints what `Cargo.lock` is missing or still holds, and its test
  fails `Generated code` when the lock file lags the manifests. Bazel resolves what the lock file
  is missing by itself and says nothing, so without the check two builds of one commit could differ.
- **flake.nix**: `cargo-nextest` and `cargo-tauri` leave, and the `llvm-tools-preview` extension
  with the llvm-cov `PATH` hook go with them (coverage runs through Bazel). The dev shell's Rust is
  pinned to the 1.94.1 release Bazel pins, so rust-analyzer and the compiler never drift.
- **The musl cross build of `tddy-sandbox-runner` is deleted** (`docker/musl-cross`, its script and
  Dockerfile): it built only with cargo and has been broken since #250.
- **The documents name Bazel**: AGENTS.md, `docs/dev/guides/bazel.md` and `ci.md`, `testing.md`,
  `tech-stack.md`, the package READMEs, the commands and the skills. `scripts/bazel-policy-docs.test.ts`
  holds them to it, and `scripts/rust-tests-ci.test.ts` holds the workflows.

Guides: [bazel.md](../guides/bazel.md), [ci.md § Bazel check](../guides/ci.md#bazel-check).
Feature docs: [build/bazel.md](../../ft/build/bazel.md).

## Decisions

- **The checks move by name, not by file.** The ruleset matches a check's name, so `bazel.yml`
  names its sum `Rust tests` and its lint `Rust lint`. Moving the jobs into `ci.yml` was the
  alternative: more to review, no gain.
- **The release build stays behind `Rust tests` on a pull request.** It is the slowest Bazel job,
  but a failure that only `-c opt` shows would otherwise turn `master` red.
- **The cargo capture of `tddy-tools analyze coverage` stays.** It serves users' cargo projects,
  as the restructure engine does.
- **A lock file that lags the manifests is refused by a script.** Running cargo's resolver through
  Bazel was the alternative, and it takes minutes.
- **The rule against `CARGO_INCREMENTAL=0` (operator, 2026-12-05) leaves AGENTS.md** with the
  cargo builds it was about.
- **The `#sccache` modifier is deleted.** It wrapped cargo's compiler calls; Bazel ignores it and has
  its own cache, shared by every worktree.
- **The musl build is deleted, not ported.** Porting it to Bazel was the alternative, for a binary
  nothing uses. The orchestrator approved the deletion.
- **The pull requests that landed just before this one skipped Bazel** (operator, 2026-12-27: #1440,
  #1438, #1430, #1405, #1411, #1435, #1441). What Bazel shows red on `master` is fixed here, where
  `Rust tests` and `Rust lint` are Bazel's and required. First one: a `tddy-discovery` test accepted
  only 0.1 s or 0.2 s for a reply delayed by 150 ms, and failed on a loaded runner at 0.3 s. The
  backend reads a clock now, and the test moves it by hand instead of waiting.
- **macOS is unproven.** The Bazel build of `tddy-desktop` on macOS has not been run; the operator
  deferred that check on 2026-12-27, and it does not hold this change.
- **Every test cargo ran runs on Bazel.** The names were compared on an early run of this branch's own
  workflows (52127028330 and 52127032067), against the 17,218 names nextest and the LiveKit leg ran on
  `aad646362`. Four were only renamed or replaced since. One had been lost: a `tddy-supervisor` relay
  test was skipped on every host for a reason that is macOS's alone. It runs on Linux again.
- **The test report reads every configuration's logs.** The 105 `tddy-desktop` tests are built for a
  platform of their own, so Bazel kept their logs apart and the report did not name them.
- **The two web-bundle targets are `manual`.** They cannot be built before the dashboard is, and the
  check fails on a named target it cannot build. They came with #1411, and `master`'s Bazel run is red
  for them until this lands.
- **Run hints that need a test environment variable name the Bazel label.** `./test` forwards only `RUST_LOG` and `RUST_BACKTRACE`, so a hint like the iOS
  simulator tests' or the codex login e2e's says
  `scripts/bazel-run.sh test <target> --test_env=<NAME>=<value> --test_arg=--ignored`; plain
  hermetic suites say `./test`.

## Backlog entries closed

- *Drop cargo takes over the coverage harness* (`2026-12-26-drop-cargo-takes-over-the-coverage-harness.md`):
  closed by decision — the cargo capture stays, as a product feature.
- *Confirm compile timings summary on CI* and *Split e2e leg compile by test target*
  (`2026-10-04-confirm-compile-timings-summary-on-ci.md`, `2026-10-04-split-e2e-leg-compile-by-test-target.md`):
  the cargo jobs they measured are gone; the Bazel times are measured in
  [ci.md § Bazel check](../guides/ci.md#bazel-check) (shards 23 to 49 minutes, release build
  56 to 58, lint 43 to 47; master, 2026-12-27).
- *The e2e leg's shared LiveKit server and deadline waits*
  (`2026-10-04-rust-e2e-leg-shared-livekit-and-deadline-waits.md`): the leg, its time limit and its
  nextest group are gone; the divergence test waits for the report now, and the three fixed session
  ids name no LiveKit room.
- *Bazel 9 feasibility* (`2026-11-28-bazel9-feasibility.md`): answered by the operator's decision.
- *Echoes a message over sandbox service served over stdio is skipped in*
  (`2026-08-15-echoes-a-message-over-sandbox-service-served-over-stdio-is-skipped-in.md`):
  nextest's skip is gone, and the test passes in the shards.
- *The capability tests have not run on CI* and *Bazel Linux sandbox gaps*
  (`2026-12-26-the-capability-tests-have-not-run-on-ci.md`, `2026-12-24-bazel-linux-sandbox-gaps.md`):
  every hermetic, `cgroups`, `host-tools` and `host-root` target passed on `master` at `89215ddf7`
  (run 52063332942), and each shard runs the sets with `--capabilities`.
- *The sharded Bazel check is unmeasured* (`2026-12-26-the-sharded-bazel-check-is-unmeasured.md`):
  the times of that run are in ci.md; the saved cache is 1.1 GB of its 4 GB ceiling.

- *Tests of `tddy-git` left out of Bazel* (`2026-12-22-bazel-tests-tddy-git.md`): none is left out, and
  all of them passed in the same run.
- *Tests of `tddy-build-qemu` left out of Bazel* (`2026-12-22-bazel-tests-tddy-build-qemu.md`): none is
  left out; the QEMU tests are `qemu` targets and Bazel brings their QEMU (#1441).
- *One skipped `tddy-supervisor` relay test* (`2026-12-22-bazel-tests-tddy-supervisor.md`): the
  half-close test runs on Linux with Bazel; what is left is macOS's and has its own entry, below.

## Backlog entries narrowed

- *Drop cargo after every build is on Bazel*
  ([`2026-12-26-drop-cargo-after-every-build-is-on-bazel.md`](../todo/2026-12-26-drop-cargo-after-every-build-is-on-bazel.md)):
  the 15/16 half closed here; 16/16's dual-API-builds half stays open.
- *Drop cargo takes over the Rust lint*
  ([`2026-12-26-drop-cargo-takes-over-the-rust-lint.md`](../todo/2026-12-26-drop-cargo-takes-over-the-rust-lint.md)):
  the required name is Bazel's; the lint-coverage guard's module walk stays open.
- *A half-closed caller socket reads as gone on macOS*
  ([`2026-12-24-supervisor-relay-half-close-reports-gone-on-macos.md`](../todo/2026-12-24-supervisor-relay-half-close-reports-gone-on-macos.md)):
  only macOS skips the test now.

## Not proven when this was written

The `tddy-desktop` Bazel build on macOS (deferred by the operator, 2026-12-27).
