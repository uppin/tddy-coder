# Continuous Integration

CI runs on **GitHub Actions** (`.github/workflows/ci.yml`). The repo is public, so
Actions is free with unlimited minutes on 4-vCPU / 16 GB Linux runners.

## What runs today

**CI lints the changed Rust code, and builds and tests it and what depends on it** (operator decisions of 2026-12-27
and 2026-12-28), in these steps of `bazel.yml`:

1. **`Compile changed Rust code`** selects the changed crates (`scripts/bazel-affected.ts --changed-out`) and compiles
   everything their lint and tests need: their libraries, and every dependency, third-party crates and macros included
   (`bazel/lint_prerequisites.bzl`). It builds no program. All of it goes into one entry of the Actions cache.
2. **`Lint changed Rust code (kof6)`** starts from that entry and runs Clippy and rustfmt, in up to six jobs, each on a
   runner of its own ([the shards](#the-shards)).
3. **`Test changed Rust code (kof6)`** starts from it too, at the same time, also in up to six jobs. A job links
   the program of each test it runs, and the programs those tests start. A test's program is deleted as soon as the
   test is done: together they take about 73 GB.
4. **`Test changed Rust code with host tools`** starts from it as well, in one job, and runs the selected tests that need
   something of the host ([below](#tests-with-host-tools)). It starts only when there is one.
5. **`Test changed Rust code with LiveKit`** starts from it in the same way, in one job, and runs the selected tests
   that need a LiveKit server ([below](#tests-with-livekit)). It starts only when there is one.

A crate is selected whole when its production code, its `BUILD.bazel` or its `Cargo.toml` changed or it lost a file,
and a test alone when only it changed. A file that Rust targets read without compiling it as a source counts for each
of them, whatever it is called: a prompt compiled in with `include_str!`, a `.proto`, a fixture, the `install` script.
Bazel's own list of inputs decides that, so a pull request is "documentation only" for these checks when no Rust target
reads what it changed. **A target that depends on a changed one, however indirectly, is built and, when it is
a test, run. It is not linted.** The dependents follow from the changed targets, not from the changed files, so a test
that only reads a crate's files is not one of them. A crate's tests, its documentation and its Markdown outside `src/`
have no dependents. Everything is selected when the module, the flags, `bazel/`, the third-party crates
or the lint changed ([which changes of the manifests](#the-root-files-and-the-manifests)). The rules of the web packages, `bazel/web.bzl` and the `bazel/web-*` programs, are the exception:
no Rust target uses them, so a change to them selects no Rust code. A pull request is compared with its merge-base with `master`. A push to `master` is compared with
the last commit whose own run passed, so it also covers the commits whose runs a newer one replaced while they waited.

### The root files and the manifests

`Cargo.lock`, the root `Cargo.toml` and the root `BUILD.bazel` name the crates of this workspace as well as the
third-party ones. A change of them selects everything unless all of this holds (`scripts/workspace-lines.ts`, which
compares the files at the merge-base and at the head):

- `Cargo.lock`: only the packages without a `source` differ, each of them is a member of the workspace, and a crate
  whose `Cargo.toml` is as before locks the same third-party crates.
- root `Cargo.toml`: only `members` and `exclude` of `[workspace]` differ.
- root `BUILD.bazel`: only entries of its lists of our crates differ: `_ON_BAZEL`, `FLAT_DEPENDENCY_PACKAGES` and the
  `-cargo-files` entries of `workspace-cargo-files`.
- The workspace asks the same of each third-party crate. crate_universe unifies features over the whole workspace, so
  for each crate, version requirement, target and normal or build dependency, the features all members ask for
  together and the default features are compared, with the features of our own crates resolved. Features that one
  crate asks another of ours for on one target only have to be as before.

A crate's own `Cargo.toml` is compared the same way, so one that asks for a new third-party feature selects
everything, also with `Cargo.lock` as it was. A file that is missing or does not parse, and a shape the comparison
does not know, select everything. The reason the step prints names the file and the crate.

When only these lines differ, the root files select what a change of any file does, and also the tests that read the
whole workspace: the readers of `//:workspace-cargo-files`, `//:Cargo.lock` and `//:Cargo.toml`, and every test that
is neither Rust nor web, `//tools/flat-dependencies:guard_test` among them. They run and are not linted. The tests that
are neither Rust nor web also run when only a crate's `BUILD.bazel` or `Cargo.toml` changed, because they check the
dependencies between targets.

**An [e2e rig](./flat-dependencies.md#the-classes) is an ordinary dependent of the program it starts.** It is built
and run when any code in the program changed. A changed `.proto` reaches it through the code generated from it.
The libraries of the program are compiled once, in the first step.

**The check `Release build`** (`.github/workflows/release-e2e.yml`) is not one of the ruleset's required checks,
and it runs beside these steps on every ready pull request and every push to `master`: it builds the binaries that
ship, with `-c opt`. On `master` it always builds, on both platforms. On a pull request it builds only x86_64, and only
when the change reaches a shipped binary: `scripts/release-scope.ts` asks `changedScope` (above) whether the change can alter every
target, reaches a program of the sets `release` or `dist` of `bazel/binaries.tsv` or the `echo_server` example, or
is one of the check's own files. The build keeps a cache of its own ([What a run keeps](#what-a-run-keeps)).

**The check `E2E rig build`** runs beside `Release build`, and neither waits for the other: it builds the e2e
rigs (packages/tddy-e2e/{coder,livekit,screen}), the test programs that start the shipped program `tddy-coder`
from outside, the same way (`-c opt`, `scripts/bazel-e2e.sh`). On `master` it always builds. On a pull request it
builds only when the change reaches a rig or the program the rigs start — the same `changedScope` selection, a rig
being an ordinary dependent of the program — or one of the check's own files. It is not one of the ruleset's
required checks.

**The check `E2E tests`** waits for both builds and runs the e2e tests with what they built
(`scripts/bazel-e2e.sh test --prebuilt`): it restores exactly the two cache entries the build jobs saved,
on a pull request with the two of `master` they started from, and
compiles nothing — a program Bazel ran itself, by its execution log, fails the check (`scripts/bazel-prebuilt.sh`). Only when a push to `master` has replaced one
of those two and it is gone does the job build what is missing. On `master` it always runs. On a pull
request it runs when the rig build does: when the change reaches a rig or the program the rigs start. Such a
change builds the release binaries too, because the rigs run against them. It is one of the ruleset's
required checks.

**The check `Web tests with Rust programs`** (`release-e2e.yml`) waits for `Release build` and runs the web tests
that start a shipped program, the Bazel targets tagged `web-rust`: the Cypress component specs of
tddy-livekit-rpc-web, which start `examples/echo_server`, and the test of tddy-rust-typescript-tests, which starts
`tddy-coder` with the dashboard bundle (`scripts/bazel-web-rust.sh --prebuilt`). It restores the release entry the
build saved, with the one of `master` that build started from, and builds no Rust: web actions run, and any other
program Bazel had to run itself fails the check. The LiveKit specs join one server that `scripts/bazel-livekit.sh`
starts from the pinned image. On `master` it always runs. On a pull request it runs when the change reaches one of
the two programs, those two packages, the dashboard or a web package any of them depends on, or what runs the suites
(`scripts/release-scope.ts`); such a change builds the release binaries too. It is not one of the ruleset's required
checks.

**The check `Web tests`** (`.github/workflows/bazel-web.yml`) builds, type-checks and tests the web packages with Bazel,
on every ready pull request that changes more than documents and on every push to `master`
([Web tests](#web-tests)). Its jobs `Web lint`, `Web build` and `Web tests` are the ruleset's required checks.
The browser test shards are a matrix, and a skipped matrix job reports no name, so none of them can be required: the
job `Web component tests` is their one fixed-name result. It passes when the plan needed no shard or every needed
shard passed, and is red when a needed shard failed or was cancelled, or the plan gave no answer. It is **not yet
required**.

The required checks `Rust build`, `Rust lint` and `Rust tests` are the results of those steps, in this order.
`Rust lint` and `Rust tests` are green only when each of their shards is. With no Rust change they pass. When the
compile job fails, the other jobs never start and all three checks are red. A changed test that does not compile turns
`Rust tests` and `Rust lint` red. **Not seen:** a link error in a changed program no test starts. **Not in the required
checks:** tests that need something of the host (tag `external`). Changed ones are linted. Those that depend on a change
are linked in the test jobs, and so are programs, because nothing else shows that they still compile. The ones that need
the host's tools, root or cgroups run in the job [with host tools](#tests-with-host-tools), and those that need a
LiveKit server in the job [with LiveKit](#tests-with-livekit); **never run** are those that need a QEMU guest or macOS.
The e2e tests run here as well as in `E2E tests`, which is now a required check too. The LiveKit suite of the e2e rigs
runs only there.

**A cancelled run has no required checks.** A push and a `ready_for_review` at the same moment start two runs of one
commit, and one cancels the other. The cancelled run reports `Rust build (cancelled run)` and so on instead of the
required names, in red, and they block nothing: the other run decides. A commit that has only a cancelled run cannot
merge, because its required checks are missing. Start its run again (`gh run rerun <id>`). A job that ran into its time limit
may count as cancelled too. The required check `Generated code` (`ci.yml`) behaves the same way.

**On `master` a run that has started finishes.** No push cancels it, in any of the four workflows (`ci.yml`, `bazel.yml`,
`bazel-web.yml`, `release-e2e.yml`). A newer commit waits for it, and of the commits that wait GitHub keeps the newest, so
the others show as cancelled without having run. The newest one covers them: `bazel.yml` tests `master` from the last
commit whose own run passed. **A red run on `master` can be about any commit since then.** The summary of the red check
links that range and lists its commits.

On a draft that is not built, the jobs of the required checks are skipped, and GitHub shows the name of a skipped job unevaluated: the
checks list has `contains(needs.*.result, 'cancelled') && …` in their place. So a draft has no required checks either.

<a id="tests-with-host-tools"></a>
### Tests with host tools

The job `Test changed Rust code with host tools` runs the tests tagged `external` that carry `host-tools`, `host-root`
or `cgroups`, and none of `livekit`, `qemu`, `web` and `web-rust`. A target tagged `cgroups` and `seatbelt` runs its
Linux half there; one tagged `seatbelt` alone does not run. They are selected like every other test: a changed one, one
of a changed package, and one that depends on the change. `scripts/bazel-affected.ts` lists them in `host-tests.txt`,
and the job starts only when that list is not empty.

- **It is one job**, without shards, with 60 minutes. Besides what the other jobs do to the host, it installs `tmux`,
  `openssh-client` and `openssh-server`, and runs `scripts/bazel-changed.ts test --host-tools` inside a `systemd-run`
  unit with a delegated cgroup subtree (`Delegate=yes`), where Bazel starts its server: the `cgroups` tests make scopes
  under it.
- **A test that finds a capability missing fails.** The job offers the host, and says so to the tests in
  `TDDY_HOST_OFFERS=host-tools,host-root,cgroups`. A jail test asks `host_offers`
  (`tddy-sandbox-fixtures`), which panics where a named capability is missing and prints `SKIP:` elsewhere.
- **A test that skips itself fails the job** (`scripts/bazel-skips.sh`): the net under it, for a test that does not ask
  `host_offers`. The test report counts such a test as passed; the log of the step names it and why.
- **The log of the step holds the log of every test**, passing ones too (`--test_output=all`).
- **A flaky test among these is not noticed.** Bazel never looks up the result of an `external` test, so a failure
  followed by a pass with the same inputs is not reported as flaky. No test is tried twice.
- **Its check is `Rust tests with host tools`**, which passes when no such test was selected. The ruleset does not
  require it, and no required check waits for the job: a red one does not block a merge. On `master` a red one makes the
  run of `bazel.yml` fail, so the next push is compared with the last commit whose whole run passed, and the snapshot
  release is not started by that run.
- **Its report** is the artifact `bazel-report-host-tools`, which `scripts/ci-status.sh` prints as
  `Rust tests with host tools`.

<a id="tests-with-livekit"></a>
### Tests with LiveKit

The job `Test changed Rust code with LiveKit` runs the tests tagged `external` and `livekit`, and none of `e2e`,
`qemu`, `web`, `web-rust`, `host-tools`, `host-root` and `cgroups`. They are selected like every other test, and
`scripts/bazel-affected.ts` lists them in `livekit-tests.txt`; the job starts only when that list is not empty. The
`e2e` rig runs in `E2E tests`, and the `web-rust` specs in `Web tests with Rust programs`. A test that needs a server
and also the host's tools, root or cgroups is offered by neither job; there is none.

- **It is one job**, without shards, with 60 minutes. It does to the host what the other jobs do, and runs
  `scripts/bazel-changed.ts test --livekit`, which hands the listed tests to `scripts/bazel-livekit.sh`: that starts
  [one server](#the-shared-livekit-server) for them and stops it on every exit.
- **A server that does not answer fails the tests.** `LiveKitTestkit::start()` returns an error then, and these tests
  have no way to skip themselves.
- **A flaky test among these is not noticed**, as for the tests with host tools: they are tagged `external`. No test is
  tried twice.
- **Its check is `Rust LiveKit e2e tests`**, which passes when no such test was selected. The ruleset does not
  require it, and no required check waits for the job. On `master` a red one makes the run of `bazel.yml` fail, as for
  the job with host tools.
- **Its report** is the artifact `bazel-report-livekit`, which `scripts/ci-status.sh` prints as
  `Rust LiveKit e2e tests`.

### The shards

The compile job lists what changed in the artifact `changed-targets` of the run, one Bazel label a line:
`changed-targets.txt` has the changed targets, `changed-tests.txt` the tests that run, and `linked-dependents.txt` the
programs and host tests that are only linked; `host-tests.txt` has the tests that run
[with host tools](#tests-with-host-tools), and `livekit-tests.txt` those that run [with LiveKit](#tests-with-livekit). It then deals the first list to six shards of the lint and the other two
to six shards of the tests (`scripts/bazel-changed-shards.ts`), and starts a job for each shard that got a target.

- **The shard of a target follows from its label alone** (its SHA-256 modulo 6). So it stays in its shard in every run,
  whatever else changed, and the shard finds its result in the entry it saved before.
- **The targets of one crate are spread over all shards,** because most changes touch few crates. The split is by number
  of targets, not by duration: for the tests, linking the programs takes longer than running them.
- **Every shard of the lint first shows that the lint can fail** (`bazel-lint.sh --canaries`), which takes a minute.
- **To change the number,** change `--of 6` in the compile job. The number is in the names of the shards and of their
  entries, so the new shards start without results.

### What a run keeps

**The cache entries** (`bazel-changed-v2-…`) are one per run: the key ends in the run's id. The compile job starts from
two of them, and compiles only what neither holds:

| Entry | Holds | Who reads it |
|---|---|---|
| the newest one of `master` | what the whole workspace needs | every run |
| the newest one of this pull request | everything its runs compiled, and nothing of `master`'s | its own runs only: GitHub shows it to no other |

- **A pull request's newest entry is the sum of its runs.** Each run saves what it took from the entry before together
  with what it compiled, also when the compilation fails or a push cancels it. A run cancelled before it compiles saves
  nothing.
- **It is read together with `master`'s,** and a copy of that in every pull request's would fill the 10 GB. The jobs
  after the compile job restore both: the pull request's of this run, and the one of `master` that this run started from.
- **Bazel's lock file goes with it.** The compile job adds `MODULE.bazel.lock` to its entry, and the jobs after it start
  from that file. Without it each resolves `MODULE.bazel` and `Cargo.lock` again and downloads 0.3 GB for it: fetching and
  analysing the whole workspace took 99 to 103 s without the file and 59 to 60 s with it. A file made for another
  `Cargo.lock` saves nothing (100 to 102 s), which is why it is the run's own and not `master`'s.
- **When `master`'s entry changes between two runs,** the next run starts from the new one, compiles what is gone from
  it and keeps that in its own. When it changes during a run, the clean-up leaves the old one until the run is finished.
  Should it be gone all the same, the later jobs take the newest and compile the rest. No job fails for it.
- **A push to `master` compiles everything**, most of it from the entry before, so that its entry is whole. It saves
  only when that succeeds.
- **An older entry is never wrong.** Bazel looks a result up by everything it is made from, so what changed is simply
  missing.
- **Size.** What the whole workspace needs is 4.4 GB, 1.1 GB in the Actions cache. A pull request's entry holds only
  what its change made Bazel compile: 93 MB and, after its next commit, 213 MB for one that selected every Rust target
  (#1481, 2026-12-28). Such a run spends five to six minutes in Bazel with these entries, over one of them on the analysis,
  and most of the rest in the longest chain of crates that depend on each other. A run whose results are all kept already
  (#1524, 2026-12-28, the same commit again) ran no action: 3,329 results came from the cache, Bazel took 124 s and the
  whole compile job 4 min 22 s, against 223 s and 5 min 44 s for the run before with 67 actions. Above 8 GB, unpacked, it drops what was used longest ago. `Drop superseded results` keeps the newest entries of `master` and of each open pull request, up
  to 8.5 GB in all ([below](#superseded-entries)).

**The lint and the tests keep their results too** (one entry for each shard, such as
`bazel-changed-v2-…-lint-3of6-…` and `-tests-3of6-…`), added up over the runs
in the same way. A shard starts from `master`'s entry of the same shard and its own newest one of the pull request. So a run repeats only
what failed or changed:

- **Changed means: any file of the crate, or something it depends on.** The tests of a crate have all its files as
  inputs, so one changed file runs all of that crate's tests again.
- **The programs of the tests are not kept,** only their digests: together they take about 73 GB. Bazel finds the pass of
  a test by the digest, and links a program again only when its test has to run (`--rewind_lost_inputs`).
- **A failure is never kept.** Bazel stores only what succeeded, and no test is tried twice.
- **A flaky test is red.** A test that passes with exactly the inputs it failed with in an earlier run of the pull request
  or of `master` fails `Test changed Rust code`. The error names the test and both runs. Its pass is not kept, so it
  runs, and is red, in every run until its inputs change: fix its race. If the failure came from the runner itself, such
  as a full disk, delete the entry it is remembered in (`gh cache delete <key>`).
- **What this does not notice:** a flaky test that passes the first time, and a failure in a run that was cancelled. The
  push to `master` runs the test again, because a pull request's results are not `master`'s.

The jobs reach the entries through a small HTTP cache on the runner (`scripts/bazel-results-cache.ts`). `master`'s are
only read. On `master`, what a run uses of the entry before is added to its own, which is then whole. A `--disk_cache` would keep a second copy of every test program.

**The check `Release build` keeps a cache of its own** (entries `bazel-changed-v2-…-release-…`), one per run like
the ones above. Its build job starts from the newest entry of `master` and, on a pull request, from its own branch's
newest one, saves what it built — a failed or cancelled pull-request run saves too, on `master` only a whole
build — and drops the oldest results above 8 GB. Nothing reads these entries but the release build.

**The e2e rigs keep a cache of their own** beside it (entries `bazel-changed-v2-…-rigs-…`), the same way: the `rigs`
job of the check starts from `master`'s and its branch's newest entry, saves what it built, and drops the
oldest results above 8 GB. Nothing reads these entries but the rig build.

<a id="superseded-entries"></a>
**Superseded entries are deleted** at the end of each run of `bazel.yml` and `release-e2e.yml` that saved one, and when
a pull request closes (`closed-pull-request.yml`), by `scripts/bazel-cache.ts results-retention`. The newest entry of
each kind stays for `master`, for every open pull request and for every branch. An older one stays while its own run is
going, whose later jobs fail without it. A closed pull request or a deleted branch keeps none, except those of a run that is still going. Above 10 GB GitHub would drop what was read longest ago, whoever needs it, and three pull requests
that rebuild everything come to more. So above 8.5 GB the oldest entries of pull requests and branches go too, never
the newest of `master` or one of a run that is not finished. The next run of such a pull request starts from
`master`'s entry. An entry of `master` that a newer one replaced stays while a pull request's run that may have started
from it is going, and is the first to go above 8.5 GB.

**The tests of the CI scripts** run on every pull request and every push to `master`, because they read files all over
the repository. Their job is `Check generated code and test the CI scripts` (`ci.yml`), and `Generated code` is its
result. The ruleset requires it since 2026-12-28, so a pull request with auto-merge waits for it.

Every check on this page but the changed-code steps, the CI script tests, `Release build` and the web checks of
`bazel-web.yml` is switched off, and comes back one PR at a time
([the plan](../todo/2026-12-27-ci-runs-only-the-changed-rust-code.md)). The rest of this page describes the checks as
they are when switched on. To run them on a branch, start the workflow by hand:

```bash
gh workflow run ci.yml --ref <branch> -f disabled_checks=true    # also bazel.yml
```

`#forcebuild` on a draft starts what a ready pull request gets.

## The checks

Every pull request that is **ready for review** gets the checks in the table. A **draft** PR builds nothing until
it is marked ready or someone comments `#forcebuild` —
see [Draft PRs](#draft-prs). The
test checks publish a **test count**, not just a colour, so a red check names the
tests that failed. **Bazel builds the Rust**: the required `Rust tests` and `Rust lint` checks are
the Bazel workflow's ([Bazel check](#bazel-check)).

| Check | What it runs | Cold-cache time |
|-------|--------------|-----------------|
| `Rust build`, `Rust tests`, `Rust lint` | the results of the jobs for the changed Rust code (`bazel.yml`); see [What runs today](#what-runs-today) | |
| `Rust tests with host tools` | the result of `Test changed Rust code with host tools` (`bazel.yml`): the selected tests that need the host's tools, root or cgroups ([Tests with host tools](#tests-with-host-tools)); not required | |
| `Rust LiveKit e2e tests` | the result of `Test changed Rust code with LiveKit` (`bazel.yml`): the selected tests that need a LiveKit server, against one server ([Tests with LiveKit](#tests-with-livekit)); not required | |
| `Release build` | the shipped binaries with `-c opt` (`release-e2e.yml`): on `master` both platforms, on a pull request only when the change reaches one of them ([What runs today](#what-runs-today)); its packaging and desktop jobs pack a release run | |
| `E2E rig build` | the e2e rigs with `-c opt` (`release-e2e.yml`, `scripts/bazel-e2e.sh`): on `master` always, on a pull request only when the change reaches a rig or the program the rigs start ([What runs today](#what-runs-today)); runs beside `Release build`, neither waits | |
| `E2E tests` | the e2e tests run with what `Release build` and `E2E rig build` of the same run built (`release-e2e.yml`, `scripts/bazel-e2e.sh test --prebuilt`): on `master` always, on a pull request when the rig build runs; waits for both builds and compiles nothing ([What runs today](#what-runs-today)); required | |
| `Web tests with Rust programs` | the Bazel targets tagged `web-rust`, run with the programs `Release build` of the same run built (`release-e2e.yml`, `scripts/bazel-web-rust.sh --prebuilt`): on `master` always, on a pull request when the change reaches them; builds no Rust; not required | |
| `Rust build (shipped)` | off: `scripts/bazel-bins.sh`: the deployment set (`dist`) of `bazel/binaries.tsv`, built with Bazel (`ci.yml`); the VM tests install it | 20 min |
| `Generated code` | the result of `Check generated code and test the CI scripts`: `bun install --frozen-lockfile`, the CI script tests, then `scripts/generated-code.sh check` | ~3 min |
| `Web tests` | required; the Bazel targets tagged `web` of the packages that declare them, built, type-checked and tested (`bazel-web.yml`); see [Web tests](#web-tests) | |
| `Web lint` | required; the Bazel web check beside it: every package's declaration build (`:types`), the type check of its tests where the package has one (`:types_tests`), the type check of its config files where it has component tests (`:types_configs`), and the guard over the whole graph | |
| `Web build` | required; the dashboard bundle `//packages/tddy-web:dist`, built with Bazel (`bazel-web.yml`), with a check that it holds its entry document, script and style; then the static Storybook `//packages/tddy-storybook:static`, with a check that it holds every story file; see [Web tests](#web-tests) | |
| `Web test shard 1/4`…`4/4` | the component groups of the affected packages, dealt across four shards (`bazel-web.yml`); see [Web tests](#web-tests) | |

**`Rust build (shipped)` builds the deployment set the VM chain leg installs**; the shipped binaries the snapshot
packaging and desktop jobs collect come from the check `Release build`. The suites
that exec a workspace binary by path reach it through
[`tddy-workspace-bins`](../../../packages/tddy-workspace-bins/src/lib.rs)
(`workspace_bin` / `workspace_example` / `built_workspace_bin`), which resolves the profile
directory of the test's own executable (`std::env::current_exe()`), or the directory
`TDDY_WORKSPACE_BIN_DIR` names when a job stages the binaries elsewhere. Search for `current_exe` and
`TDDY_WORKSPACE_BIN_DIR` as well as `target/debug/` when listing exec sites; the pin test
`scripts/workspace-bin-paths.test.ts` fails a test that joins a literal `target/debug` path to
reach a workspace binary. Under Bazel the binaries a suite execs are staged beside the test
itself (`test_bins`), so a Rust test never depends on another job's artifact.

## Rust tests

Bazel runs the Rust suite, in the check `Rust tests` ([Bazel check](#bazel-check)): the tests of the changed code and
of what depends on it, dealt to shards ([the shards](#the-shards)). The tests that need something of the host (tag
`external`) are not in that check; they are linted when they change. Each carries a capability:
`host-tools` (tmux, OpenSSH), `host-root` and `cgroups` (a delegated cgroup subtree, after
`kernel.apparmor_restrict_unprivileged_userns=0`), which CI runs in the job
[with host tools](#tests-with-host-tools); `livekit`, which CI runs in the job [with LiveKit](#tests-with-livekit); and
`qemu` (with the QEMU of `//bazel:qemu`, which Bazel builds) and `seatbelt`, which no job offers. Run them with `scripts/bazel-acceptance.sh --capabilities`
([bazel.md § Non-hermetic tests](bazel.md#non-hermetic-tests)).

**Every test of the workspace is in Bazel.** What runs, and what a test needs, is written once per
crate in its acceptance list under `bazel/acceptance/`: a `test` line for every in-process test, a
`nonhermetic-test <capability> <label>` line for every suite that needs a capability. No test is
left out: an `excluded` line would name it, and `scripts/bazel-excluded-tests.test.ts` and
`scripts/rust-tests-ci.test.ts` fail the `Generated code` job while one exists. A new test joins
the list with its crate's next PR, and CI runs it when the change reaches it: `Test changed Rust code`, or for one
tagged `external`, the job [with host tools](#tests-with-host-tools) or [with LiveKit](#tests-with-livekit) — no
workflow edit, no filterset, no skip list.

**The LiveKit suites are the check `Rust LiveKit e2e tests`** ([Tests with LiveKit](#tests-with-livekit)). The
acceptance lists name 36 `livekit` targets — `tddy-livekit-compat-tests`, `tddy-e2e-livekit`, the testkit's own suite,
and the daemon, session-lifecycle and worktree-service suites. CI's job can run 35 of them; the one of
`tddy-e2e-livekit` is an e2e rig and runs in `E2E tests`. A new LiveKit contract suite joins
`tddy-livekit-compat-tests` and its crate's acceptance list; its Bazel target (a `nonhermetic-test livekit` entry) is
what the check runs. Logic suites never go there — they run in the crate that owns the logic, over a cheap transport,
in `Rust tests`.

A LiveKit test names its room with `LiveKitTestkit::unique_room("<purpose>")`, never a fixed
literal: on CI every LiveKit test runs in parallel against one shared server, so the room name is
the only thing keeping two tests apart. The guard test `livekit_tests_use_unique_rooms` in
`tddy-livekit-testkit` fails on a fixed room. See
[testing.md](testing.md#test-rooms-come-from-unique_room).

## Web checks

Every JS workspace package in the root `package.json` `workspaces` builds, type-checks, tests and
bundles with Bazel, in the checks `Web lint`, `Web build` and `Web tests` of
`.github/workflows/bazel-web.yml` ([Web tests](#web-tests)); `Web build` builds
the static Storybook too. The two suites that start Rust programs, the Cypress component
specs of tddy-livekit-rpc-web and the test of tddy-rust-typescript-tests, are Bazel targets tagged
`web-rust`, which the checks of `bazel-web.yml` leave out and `Web tests with Rust programs` runs
([What runs today](#what-runs-today)). Bazel is the only thing that builds and tests the web packages on CI.

| Check | What it runs |
|-------|--------------|
| `Web lint` | every package's declaration build, the type check of its tests where the package has one, the type check of its Cypress, Vite and Playwright configs where it has component tests, and the guard over the whole graph |
| `Web build` | the Bazel build of the dashboard bundle `//packages/tddy-web:dist`, checked to hold its entry document, script and style, then of the static Storybook `//packages/tddy-storybook:static`, checked to hold every story file |
| `Web test plan` | which shards a pull request starts (scripts/web-component-groups.ts); a few seconds, no Bazel |
| `Web tests` | every Bazel web target except the component groups and the `web-rust` tests: the bun `:unit` of every package |
| `Web test shard i of 4` | this shard's component groups, and in one shard the [Storybook specs](#web-checks); it starts when one of them is of an affected package, and the groups that no change reaches come from the cache |
| `Web component tests` | the one fixed-name result of the four shards (`bazel-web.yml`): green when the plan needed no shard or every needed shard passed, red when one failed or was cancelled or the plan gave no answer; not required yet, proposed |
| `Web tests with Rust programs` | the targets tagged `web-rust` (`release-e2e.yml`), when the change reaches them |

All sit behind `build-gate.yml`, as every other check does: a draft skips them unless it carries `#forcebuild`.

**Component groups.** Every package with Cypress component specs calls
`tddy_component_tests` in its `BUILD.bazel` ([bazel.md](bazel.md#the-web-packages)). One group is one
Bazel test: a Cypress process that starts Vite and the browser once and runs up to ten specs. A
group never mixes packages, so a change of one spec reruns one group.

**Storybook specs.** `//packages/tddy-web:storybook-specs` runs four end-to-end specs of the dashboard against the
static Storybook: `storybook.cy.ts`, `terminal-stories.cy.ts`, `terminal-scroll-modes-stories.cy.ts` and
`terminal-view-cap-stories.cy.ts`. It is one Cypress process, which takes the built
`//packages/tddy-storybook:static` as an input; the driver serves it on 127.0.0.1, and the run starts no other
program (`packages/tddy-web/cypress.storybook.config.ts`). The shards run it as one further group, started by a
change that affects `tddy-storybook` or `tddy-web`. By hand: `scripts/bazel-run.sh test //packages/tddy-web:storybook-specs`,
or `bun run cypress:e2e` in `packages/tddy-web`, which runs every end-to-end spec.

**What a package declares.** Its targets, in its `BUILD.bazel`. To run one here: `scripts/bazel-run.sh test //packages/tddy-ui-web:unit`.

**Affected packages.** The plan job takes the packages the PR's diff affects from `scripts/web-workspace.ts`; pushes to `master` and dispatches take every package. A package is affected when a file under its directory changed; when a workspace package it depends on is affected, transitively (`workspace:*` in `dependencies` or `devDependencies`); or when a global input changed: root `package.json`, `bun.lock`, `bunfig.toml`, `flake.nix`, `flake.lock`, `build-gate.yml`, `scripts/web-workspace.ts`, `scripts/web-package-boundary.ts` or `scripts/vite-prebundle.ts`. The component shards also count what only the component tests are built from (`COMPONENT_TEST_INPUTS`): `MODULE.bazel`, `.bazelrc`, `.bazelversion`, `pnpm-lock.yaml`, `bazel/web.bzl`, the two drivers in `bazel/` and `bazel/web-component-port.mjs`, `bazel-web.yml` and `scripts/web-component-groups.ts`.

**Pre-bundled dependencies.** Every package's `vite.config.ts` takes its `optimizeDeps` from `scripts/vite-prebundle.ts`: the specs, support files and sources as scan entries, and the heavy dependencies the package can resolve as `include`. Without it, Vite under Cypress could meet a dependency mid-run, re-optimise and reload, and the spec in flight failed with "Failed to fetch dynamically imported module …/cypress/support/component.ts".

**When a dependency still escapes the pre-bundle.** The same file's `prebundleDiagnostics()` plugin, in every package's `vite.config.ts`, names it. Cypress keeps the Vite dev server's own output out of the job log, so the plugin prints its own lines on stderr, all prefixed `[vite-prebundle] <package>:` — one `watching the dependency optimiser` line per dev server, then `dependency discovered mid-run: <name> (<resolved path>)` for each dependency the pre-bundle missed, `re-optimised and reloading the page; dependencies discovered mid-run: <names>` for the reload that kills the spec in flight, and a copy of any Vite optimiser warning or error (a failed scan, for one). To diagnose a red group that failed at spec load, grep the shard's run log for `[vite-prebundle]`, then add the named dependency to `PREBUNDLED` (or its importer to the scanned `entries`). The plugin only observes; it never fails a run.

**Sharding.** `scripts/web-component-groups.ts` cuts every package's specs, in sorted order, into groups of ten, and deals the groups to four shards, each group whole, so that the shards hold about as many specs as one another. The plan job prints the shards a pull request starts: the ones that hold a group of an affected package — a pull request that reaches no package with component specs starts none. A shard runs its groups with one Bazel invocation, two at a time on the 4-core runner, and publishes the JUnit XML of its groups with the check's own annotations.

Two at a time is a choice with margin. Four groups of tddy-workspace-web, held to four cores of a busy
16-core host (load about 35), took 325 s two at a time and 236 s four at a time, and each group took up
to 154 s and 233 s. All passed both ways. Longer groups leave less room below the specs' own timeouts.

**Two causes of "Failed to fetch dynamically imported module" that are not the pre-bundle's.** An npm package that
a spec imports and its component target does not declare: `scripts/bazel-web-cluster.test.ts` names it. And, on a
host shared with other work, a container that starts or stops while a page loads: the browser drops its requests when
a network interface changes. The component shards start no container.

`scripts/bazel-web-cluster.test.ts` pins this shape: every component spec in exactly one group, no group mixing two packages, the groups declared by every package that has specs, the shards running side by side, a red shard not hiding the others, and the shards starting from master's results and their own earlier ones. It also pins that every end-to-end spec is a Storybook spec or named as one that no Bazel target runs, and that the shards run the Storybook specs. tddy-livekit-rpc-web's group is not in the shards: it needs a Rust program. `scripts/web-workflows.test.ts` pins the workflows: no `web-*.yml` per-package workflow, `bazel-web.yml` with `Web lint` and `Web build` beside `Web tests` and its shards.

## Web-only and docs-only PRs

The build gate classifies every `pull_request` run into one of three **CI modes** from the PR's
**cumulative** changed-file list — every file changed between the merge-base with `master` and the
PR head (`scripts/ci-web-only.ts --master origin/master --head <sha>`, printed beside `build` and
`profile` as `needs.gate.outputs.mode`). The whole stack decides the mode: a frontend-only PR
stacked on an unmerged Rust-changing PR classifies `full`, while a stack that is web-only all the way down keeps
the fast path. A push to `master` or a manual dispatch is always `full` — the
classifier is consulted only for PRs.

| Mode | When | What runs |
|------|------|-----------|
| `full` | anything the allowlist does not recognise, an empty diff, and every push/dispatch | everything, exactly as before this section existed |
| `web-only` | every changed path is a JS workspace package (the root `package.json` `workspaces` list) or a recognised web CI input, none is a [Rust input inside a web package](#rust-inputs-inside-web-packages), and at least one path is a web one | every web check, with the Rust jobs that follow the mode skipped |
| `docs-only` | every changed path is `docs/**` or a `*.md` file outside the Rust crates | `Generated code`, `Web lint` and the three Rust checks, which [ask Bazel](#bazel-check) — `Web build`, the component shards and the Bazel check [`Web tests`](#web-tests) all skip. `Web lint` runs: it builds no Rust |

**Fail-closed by design.** The classifier recognises the JS workspace package directories, the web
CI inputs (`root package.json`, `bun.lock`, `bunfig.toml`, `pnpm-lock.yaml`,
`pnpm-workspace.yaml`, `scripts/web-install-scripts.json`, `scripts/web-lockfile.ts`, `bazel-web.yml`,
`scripts/web-workspace.ts`, `scripts/web-package-boundary.ts`,
`scripts/vite-prebundle.ts`) and the web rule tests the `CI script tests` step runs — and **nothing else**.
Any Rust crate path, `proto/`, `Cargo.*`, `flake.*`, `.github/workflows/ci.yml`/`build-gate.yml`/`snapshot.yml`,
`scripts/ci-*`, `scripts/snapshot-*`, `install`, an unknown top-level path, or an empty diff is
`full`. `ci.yml` and `build-gate.yml` are deliberately excluded: the machinery that decides the
mode always re-runs the whole gate it gates. The classification is pinned per trigger family by
`scripts/ci-web-only.test.ts`, and the cumulative merge-base rule by
`scripts/ci-web-only-stacked.test.ts`.

### Rust inputs inside web packages

Some paths inside a web package belong to Rust, so a change to one (edit, deletion or rename) is `full`:

- everything inside a Cargo workspace member (the root `Cargo.toml` `members`), such as
  `packages/tddy-desktop/src-tauri`, its `.md` files included, because a crate can compile one in;
- the fixtures and manifests that Rust tests read, listed in `RUST_TEST_INPUTS` (`scripts/ci-web-only.ts`);
- any `BUILD.bazel`.

A web package that hands a new file to a Rust test exports it from its `BUILD.bazel` with `exports_files` and adds it
to the list. `scripts/ci-web-only.test.ts` fails when an exported file is not listed, when a listed file is missing, and
when such a `BUILD.bazel` declares anything but `exports_files`.

**Reading a web-only PR's checks.** `Rust tests`, `Rust lint` and `Rust build` do not follow the mode. Their compile
job asks Bazel what changed, and with no Rust target among it the three pass after about a minute and a half. The jobs that do
follow the mode (the VM suites) report as **skipped**, and GitHub
counts a skipped check as satisfied. The check `Release build` does not follow the mode either: on a
web-only pull request the change reaches no shipped binary, so it passes without building.

## Bazel check

`.github/workflows/bazel.yml` is where the Rust checks live: Bazel is the only thing that builds
this repository's Rust, and the workflow carries the three names the `master` ruleset requires:
**`Rust build`**, **`Rust tests`** and **`Rust lint`**, the results of its jobs for the changed Rust code
([What runs today](#what-runs-today)). They run on every ready pull request and on every push to `master`. A red one
blocks a merge.

| Job | What it does |
|---|---|
| `Compile changed Rust code`, `Test changed Rust code`, `Lint changed Rust code` | see [What runs today](#what-runs-today) (`scripts/bazel-changed.ts`) |
| `Test changed Rust code with host tools`, and its check `Rust tests with host tools` | the selected tests that need the host; not required ([Tests with host tools](#tests-with-host-tools)) |
| `Test changed Rust code with LiveKit`, and its check `Rust LiveKit e2e tests` | the selected tests that need a LiveKit server; not required ([Tests with LiveKit](#tests-with-livekit)) |
| `Drop superseded results` | keeps the newest cache entries of those jobs ([superseded entries](#superseded-entries)) |
| `Bazel cache`, `Bazel cache retention` | switched off. When on, on a `master` push only: fetches every download and saves the cache. Not part of any required check: a failure here turns the run red |

- **When**: every pull request (the same trigger list `ci.yml` has), every push to `master` and a
  manual dispatch. `#forcebuild` dispatches it too, on a draft's head.
- **Where**: GitHub's Ubuntu 24.04 x86_64 runner (`ubuntu-24.04`, pinned) with the image's bazelisk, pinned to
  `.bazelversion`. The C/C++ toolchain, fontconfig and the media libraries come from Bazel (#1369); the jobs that
  build install only `pkg-config`, and allow unprivileged user namespaces
  (`kernel.apparmor_restrict_unprivileged_userns=0`), which the jail suites make. The job with host tools also installs
  `tmux` and OpenSSH.
  `tddy-desktop` builds and tests there too, against a sysroot of its own that Bazel assembles from pinned packages
  ([bazel.md § The desktop sysroot](bazel.md#the-desktop-sysroot)); no job installs a GTK or WebKit package.
- **What**: the changed code and what depends on it, over the graph `bazel query //...` reports
  (`scripts/bazel-affected.ts`). The selection rules: [bazel.md § CI](bazel.md#ci).
- **Coverage capture**: no CI job runs a real capture. `scripts/bazel-coverage-check.ts`, run by hand, does: a
  real `tddy-tools analyze coverage` and `report` of `packages/tddy-code-analysis` through Bazel, which checks that
  both kinds of harness ran and passed, that sources are named by their repository paths and that the report joins
  them. Its own tests, `scripts/bazel-coverage-check.test.ts`, run in *CI script tests*.
- **Test results**: Bazel's `test.xml` has one case per target, so each test job reads the `test.log`s and reports
  one case per Rust test on its job (`scripts/bazel-junit.ts`). `scripts/ci-status.sh` prints each shard's counts under
  `Rust tests shard kof6`, and `--failures` the failing tests, from the `bazel-report-k` artifacts of a `bazel.yml` run
  on the head: the pull request's own, or on a draft the one `#forcebuild` dispatched.
  A target that crashed or timed out with no failed test is reported as a failed case named after the target. A
  target that does not build has no log and no case: the job's build step names it.
- **No check run of their own**: the shards publish no check run each. A check run made with the workflow token
  goes into whichever workflow's check suite GitHub picks, and on #1399 they were listed under `Storybook`, where
  they read as its failures. So a shard only annotates its own job (at most ten failed tests, GitHub's limit per
  step; the `bazel-report-k` artifacts have them all), and the check `Rust tests` is the one job that stands for the
  shards.
- **No retries**: a test that fails once fails the check. A flaky test is red and gets a real fix
  ([Flaky tests](#flaky-tests)).
- **Release build**: master ships `-c opt`, where debug assertions are off, and code under
  `#[cfg(debug_assertions)]` that is still called there breaks only then (#1323). The check `Release build`
  (`release-e2e.yml`) builds the shipped binaries that way. No CI job builds code that is in no shipped binary with
  `-c opt`.
- **Lint**: `Rust lint` takes rustc, clippy and rustfmt from Bazel's toolchains, and `-Dwarnings` with clippy's
  defaults, over what [What runs today](#what-runs-today) selects.
- **Cache**: every job restores the newest `bazel-v1-…` entry, which holds Bazel's repository cache (the
  downloads); only `Bazel cache`, on a `master` push, saves one, and `Bazel cache retention` then deletes the older
  ones — see the `bazel-` row of [Caching and the 10 GB budget](#caching-and-the-10-gb-budget). What Bazel built is
  kept between runs in the entries of [What a run keeps](#what-a-run-keeps); CI keeps no disk cache
  (`common:ci --disk_cache=`), because a second copy of every output filled the runner's disk.
- **Concurrency**: a new push to a pull request cancels the run in flight — the older result is worthless once the
  branch moves. On `master` a run that has started finishes ([What runs today](#what-runs-today)).

The selection and the workflow are pinned by `scripts/bazel-affected.test.ts`, `scripts/bazel-ci.test.ts`,
`scripts/bazel-cache-ci.test.ts`, `scripts/rust-tests-ci.test.ts`,
`scripts/superseded-master-ci.test.ts`, `scripts/ci-status.test.ts`, `scripts/bazel-changed.test.ts`,
`scripts/bazel-changed-shards.test.ts` and `scripts/bazel-lint.test.ts`; the report by `scripts/bazel-junit.test.ts`.
All run in *CI script tests*.

## Web tests

`Web tests` (`.github/workflows/bazel-web.yml`) runs the targets tagged `web` of the packages that call
`tddy_web_package` ([bazel.md](bazel.md#the-web-packages)), the targets tagged `component` (the component groups and
the [Storybook specs](#web-checks)) left out — they run in its shards. It compiles no Rust and loads no Rust package.

Beside it in the same workflow, `Web lint` type-checks the packages and runs the dependency guard, and
`Web build` builds the dashboard bundle `//packages/tddy-web:dist` — the same target the production
desktop app embeds and the releases ship — and checks that it holds its entry document, script and style.

The component groups ([Web checks](#web-checks)) run in the jobs `Web test shard i of 4`. The plan job
works the affected packages out of the pull request's diff with `scripts/web-component-groups.ts` and
starts only the shards that hold a group of one of them. A shard runs its groups with one
`scripts/bazel-run.sh test --keep_going`, two groups at a time on the 4-core runner ([Web checks](#web-checks)).

It has a workflow of its own, on the same GitHub-hosted runners as every other check. It shares no job, cache entry or
queue with the Rust checks. All jobs of the account count against one limit of twenty at a time, so this
workflow may hold ten of them at most (`scripts/bazel-web.test.ts`).

`Web tests` starts from the newest cache entry of `master` and the newest one of its own branch, and saves its
results as the next entry, also when a test failed; a pull request's entry leaves out what master's holds. A
shard starts from the entry of `Web tests` on master — the downloads and the code of every package — then from
the newest entry of its shard on master, then from its own earlier one. It saves its results as the next entry of its shard, also when a test failed,
never when the run was cancelled. That entry leaves out what master's entry of `Web tests` holds, and in a pull
request also what the shard's own entry on master holds. A shard whose list of groups cannot be made, or is
empty, fails. `scripts/bazel-cache.ts results-retention` deletes the entries that a newer one of the same ref and
shard replaces, the ones of closed pull requests, and the oldest when all caches together are too large.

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

The job also runs `bun scripts/web-lockfile.ts check`: Bazel's `pnpm-lock.yaml` against
`bun.lock`, the versions it is derived from (docs/dev/guides/bazel.md § The web packages).

On a host without nix, both halves of `Generated code` that need no build — the
CI script tests and this check — run with the same tool versions:

```bash
scripts/run-ci-script-checks.sh            # both halves; `script-tests` or `generated-code` for one
```

The script downloads `bun` from the private npm registry, checks it against a
pinned hash, and lets it install the tools `bun.lock` names into
`${XDG_CACHE_HOME:-$HOME/.cache}/tddy/ci-script-tools/<key>`, so a run needs no
repository `node_modules` (`vite-prebundle.test.ts` is reported as not run
without one) and a second run installs nothing.

Every step that installs `bun` in a workflow names the version that `MODULE.bazel` pins, which is also the one of the nix
shell. `scripts/bazel-ci.test.ts` fails when one names another version or none. So a bump changes them all in one pull
request, and a release of `bun` changes no check by itself.

bun is the only package manager here: `scripts/no-npm-no-yarn.test.ts` fails when
a script, a workflow, a `package.json`, a Bazel file or a Rust program calls
`npm`, `npx`, `yarn` or `corepack`. Run a package's program with `bun x`.

The CI job uses no nix either. It takes `bun` and `node` from GitHub's setup actions, each pinned in `ci.yml` to the
version in the nix shell. A bump of `flake.lock` that changes one of them changes the pin too.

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

The counts and the failing test names of `CI` and the web checks come from check runs published by
`mikepenz/action-junit-report`, so they are available over the API — no artifact
download, no log scraping. The Bazel shards publish none ([Bazel check](#bazel-check)): the script
downloads their `bazel-report-*` artifacts from the `bazel.yml` run on the head,
and prints their counts under `Rust tests shard kof6`. The underlying calls, if you want them directly:

```bash
gh pr checks                                     # per-check status
gh api repos/{owner}/{repo}/commits/$SHA/check-runs \
  --jq '.check_runs[] | "\(.name): \(.output.title)"'   # "N tests run, M passed, K failed"
gh api repos/{owner}/{repo}/check-runs/$ID/annotations  # one annotation per failed test
gh run view $RUN_ID --log-failed                 # raw log of failing steps only
```

The report files of the Rust test shards can be downloaded too, for anything the API does not cover:

```bash
gh run download $RUN_ID --pattern 'bazel-report-*'
```

## What the gate does not cover

The gate is scoped so that **red always means a regression**. These are excluded
deliberately, and each exclusion is coverage you still have to get locally:

| Excluded | Why |
|----------|-----|
| The QEMU suites of `./vm-tests` not in the CI legs | `#[ignore]`d by design; need a QEMU guest and a base image that is never downloaded. Four of the ten suites run, in part or whole, in the separate VM workflow below |
| macOS-only paths | `seatbelt` targets are built in the Bazel check, never run — the runner is Linux |
| Cypress **e2e** specs, except the [Storybook specs](#web-checks) | They start a Rust program, join a LiveKit server, or both |
| `tddy-desktop` tests | It has none that run without Tauri. Its front end is tddy-web's bundle, `//packages/tddy-web:dist`, which `Web build` builds and checks on a web change, and which the release run compiles into the app |

The Rust suite has no skip list of its own: the acceptance lists under `bazel/acceptance/` name
every test that runs, and an `excluded` line there fails the `Generated code` job
(`scripts/bazel-excluded-tests.test.ts`, `scripts/rust-tests-ci.test.ts`).

## VM tests (separate workflow)

`.github/workflows/vm-tests.yml` runs the QEMU-backed production tests, and it
is **not a required check**. Separate from `ci.yml` on purpose: these boot real
guests, and a CI run should report its own result rather than stay in progress
until a VM finishes.

**It is switched off since 2026-12-27** (operator's decision: its jobs took runners the required checks
waited for). The file is unchanged and the workflow is disabled in GitHub, so no pull request or push
starts it: `gh workflow enable vm-tests.yml` turns it back on. Until then no test that boots a guest runs
in CI. Run them on a host with KVM (`./vm-tests`). The `qemu` tests that boot none are tagged `external`, so no
CI job runs them either.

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

| `VM images (qemu-img)` | every qemu target's tests that are not `#[ignore]`d (81), then `vm_library_acceptance`'s one ignored test | Overlays, the image library, manifests, seed ISOs: what drives `qemu-img` and boots nothing, with the QEMU of `//bazel:qemu` |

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

The aarch64 half of the shipped binaries is built natively, as the second leg of the `Release
build` job's matrix (`release-e2e.yml`, on `ubuntu-24.04-arm`). Native, not emulated: Bazel builds
for the host it runs on, and GitHub's arm64 Linux runners are free for public repositories. Bazel's
repository cache (`bazel.yml`) is written on x86_64 only, so this leg downloads its toolchain and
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

**KVM is optional to the code and mandatory in practice.** `tddy_vm::host_default_accel()`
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

The job `Test changed Rust code with LiveKit` runs its tests through `scripts/bazel-livekit.sh`, which
owns the server: with `LIVEKIT_TESTKIT_WS_URL` set it uses that server and leaves it running; without
it, the script starts one of its own with `scripts/livekit-ci-server.sh` and stops it on every exit, a
failed run included. `start` runs the pinned image, waits for the Twirp API (bounded by
`LIVEKIT_CI_READY_TIMEOUT_SECS`, default 60; on timeout it prints the URL and the container's logs and
fails), and appends `LIVEKIT_TESTKIT_WS_URL` to the file `$GITHUB_ENV` names, so `LiveKitTestkit::start()` reuses it
instead of launching a container. Each of the three ports (signalling, ICE/TCP, ICE/UDP) is published on the same
number inside and outside the container, because LiveKit embeds its container ports in ICE candidates.

**Runs on one host do not share a server.** `start` draws a random block of three ports for each run, draws again
when Docker reports it taken, and records the id of the container it created in the same file. `stop` removes that
id and nothing else, so it is safe to run twice, after a failed start, and beside the runs of other worktrees.

On CI only that job, `release-e2e.yml` and a developer start a server.

Locally the script is the way in: `scripts/bazel-livekit.sh`, which runs every test the acceptance lists name — or `scripts/bazel-livekit.sh <label>`
for one suite — builds the `livekit` targets (`--config=livekit`, four tests at a time against the
one server) and cleans its server up. Bazel runs the script's Bazel through
`scripts/bazel-run.sh`'s empty environment, so the URL reaches the tests as an explicit
`--test_env`, never as an inherited variable.

The image is pinned in one file, `.config/livekit-server.image`, read by the script,
`./run-livekit-testkit-server` and (compiled in) the testkit. It is never `:master`. Changing it is
a one-line edit.

The specs of tddy-livekit-rpc-web join such a server too: `scripts/bazel-web-rust.sh` runs them through
`scripts/bazel-livekit.sh`, and each echo server and its client have a room and identities of their own. A developer
who runs Cypress without `LIVEKIT_TESTKIT_WS_URL` gets a container from
`cypress/support/livekitDockerTestkit.ts`, which starts the image of `.config/livekit-server.image`.
`./run-livekit-testkit-server --stop` removes the local reusable server.


## Flaky tests

On CI every LiveKit test runs against one shared server, each in its own room, so the old
one-container-per-test port race is gone. Under Bazel the `livekit` config keeps a fixed width
(`--local_test_jobs=4`, `--test-threads=1`). A local run without `LIVEKIT_TESTKIT_WS_URL` still
starts a container per test and can still lose that race; `./run-livekit-testkit-server` avoids it.

The Bazel checks never retry ([Bazel check](#bazel-check)): a test that fails once fails the check,
a flaky test is red until its race is fixed, and `scripts/bazel-ci.test.ts` keeps
`--flaky_test_attempts` and `flaky =` out of the build. Developer runs do not
retry either.

Parallel runs exposed two tests that had only ever passed because they ran alone, both fixed in their
own packages: `session_agent_remote_acceptance` used one fixed session id, so concurrent fleets met in
one `session-{id}` room under identical daemon identities and evicted each other; and
`stdio_remote_control_acceptance` (now `packages/tddy-e2e/coder/tests/`) probed its gRPC port on `127.0.0.1` while `tddy-coder` binds
`0.0.0.0`, which on Linux a LiveKit client's WebRTC TCP candidate on another address can already
hold. **Anything a LiveKit test names on the shared server — a room, a session id that becomes a
room — must be unique per process**, not just per test inside one process: `#[serial]` orders only
the tests of one binary.

## Master builds release

Since #snapshot 2/4, a push to (or a manual dispatch on) `master` builds the
**release** profile: the build gate decides the profile once —
`scripts/ci-profile.sh`, unit-tested by `scripts/ci-profile.test.ts` — and
exposes it as its `profile` output (`debug` | `release`, also the `target/`
subdirectory the profile builds into). Every job that compiles or stages
binaries reads `needs.gate.outputs.profile` and derives its Bazel flags from it;
only its final binaries leave the jobs:

- The check `Release build` runs
  `scripts/bazel-bins.sh --profile release` (`bazel build -c opt`) over the
  `release` and `dist` sets, the desktop app on a release run, and
  `echo_server`, on `ubuntu-24.04` and
  `ubuntu-24.04-arm`, and stages the release set from `target/release`: exactly
  what `./install` ships plus `tddy-supervisor`, read from install's
  `INSTALLED_BINARIES` by `scripts/stage-release-set.sh` (its own tests,
  `scripts/stage-release-set.test.ts`) — the list is never restated in a
  workflow — and uploads it as `tddy-release-<triple>` (1-day artifacts) for the
  snapshot's packaging jobs. On `master` every commit is built, and a push builds
  everything the snapshot holds: the packaging and desktop jobs run on every
  release run. The desktop app is built by the build job beside the release
  binaries — the same command and cache — and the desktop jobs only wrap it.
- `Rust build (shipped)` (`ci.yml`) builds only the `dist` set in the gate's
  profile, for the VM tests to install.
- The web suites that need Rust build their `tddy-coder` / `echo_server` fixtures with
  `scripts/bazel-bins.sh --profile release` and point the suites at them through
  `TDDY_WORKSPACE_BIN_DIR`.

No job of CI or Web touches a cargo cache: nothing builds Rust with cargo, and
the workflow-structure properties above are pinned by
`scripts/master-release-ci.test.ts`, which reads the workflows as data
(`Bun.YAML`). The real proof of a release run is master's own run after merge.

### Running the release jobs from a branch

Some code runs only with the release profile: the
release build of arm64, which only `master` gets, and the web bundle and the snapshot package and
snapshot desktop jobs, which a pull request skips. A pull
request cannot see that it broke one. A manual run of `release-e2e.yml` takes a
`profile` input (`scripts/ci-profile.sh` reads it, on a dispatch only;
anything but `debug` or `release` fails the gate):

```
gh workflow run release-e2e.yml --ref <branch> -f profile=release
```

The desktop and packaging jobs take the web bundle from the same run's `Web
bundle for the snapshot` job, so one dispatch is enough. The run publishes
nothing: `snapshot.yml` publishes pushes to `master` only. `ci.yml` takes the
same input; there it decides only the profile the fixtures build in.

A dispatch builds the branch head, not the merge with `master`: whatever the
release build needs from `master` has to be in the branch.

## Snapshot release

After every push to `master` whose CI, Bazel and Release build runs have all
finished green, GitHub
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
AppArmor profile, and `examples/echo_server`, the example the web-side suites
exec), `tddy-snapshot-amd64.deb` and `tddy-snapshot-arm64.deb`
(built by `scripts/package-deb.sh`, the same script `publish.sh` calls),
`tddy-desktop-snapshot-amd64.deb`, `tddy-desktop-snapshot-x86_64.AppImage`,
`tddy-desktop-snapshot-arm64.deb` and `tddy-desktop-snapshot-aarch64.AppImage`
(the Linux desktop app, #snapshot 4/4), `tddy-web-snapshot.tar.gz`, and
`SHA256SUMS` over all of them. Asset names
never contain the commit; the CLI `.deb`'s *package version*
(`<crate version>~snapshot.<UTC yyyymmddHHMM>.<sha7>`) does, so apt orders
snapshots by build time and below the release they precede.

**What is checked before a publish.** The `Snapshot package (<triple>)` jobs of
the release run (`release-e2e.yml`) run on release runs only, without nix: they
download the platform's
`tddy-release-<triple>` from the same run and check it with
`scripts/check-portable-binary.sh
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
The release run's build job hands its bundle on as the `tddy-web-dist` artifact — built with the
binaries of the same commit and uploaded once, from the x86_64 job, with
`scripts/bazel-web-dist.sh`, so the artifact holds the files at the top — and the packaging jobs of
the run download it, release runs only.

The release run's `Snapshot desktop (<triple>)` jobs run on release runs too, one per
platform on `ubuntu-22.04` / `ubuntu-22.04-arm`. They only wrap the app: the build
job compiled it beside the release binaries, against Bazel's own sysroot of pinned
Ubuntu 22.04 packages with WebKitGTK 4.1, and uploaded it, and the desktop job
downloads it. The desktop job installs apt's `libwebkit2gtk-4.1-dev` because the
AppImage's `linuxdeploy` walks the binary's shared libraries on this host — the
`.deb` then depends on the distro's own `libwebkit2gtk-4.1-0` and the AppImage
bundles a coherent Ubuntu 22.04 stack. `linuxdeploy`, its AppRun and its GTK plugin
come from the Actions cache (`desktop-bundle-tools-<arch>-<hash of
scripts/bundle-desktop.sh>`): the script downloads them only when the entry is missing,
and checks each against its pinned sha256 either way. The glibc floor of the desktop assets is
22.04's 2.35, and the embedded dashboard is
the web bundle of the same run (`tddy-web-dist`, built by the build job beside
the binaries, which the app embedded at compile time), so the app
carries the bundle the publisher ships rather than a rebuild. `./release --desktop --installers` makes the
bundling call `tauri build --bundles deb,appimage` used to; the bundles are renamed to the
stable names and uploaded as one 1-day artifact per platform.

The publisher runs once CI, Bazel or the release build completes on master (runs are serialised;
the second trigger's decision is a deliberate no-op). The run it publishes is the
release run (`release-e2e.yml`) of the same commit — the binaries are its
artifacts, whatever run
triggered it. It is looked up whether or not it has finished: the decision, taken a minute later, says
whether its checks are green. It refuses to publish a
pull request, a fork, a non-master ref, a run whose checks did not all
conclude `success` — the ruleset's required set (§ Making the checks required),
the check `Release build`, and `Snapshot package (<triple>)` and `Snapshot
desktop (<triple>)` per platform — and it never moves `snapshot`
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
  `~/.cache/tddy/snapshots/<sha>/`, so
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

GitHub gives the repo 10 GB of Actions cache, evicted LRU. Two caches compete
for it:

- The nix store is cached by `nix-community/cache-nix-action`, keyed on
  `flake.nix` + `flake.lock`, capped at 5 GB. **`Rust build` is the only job
  that writes it**. **The arm64
  jobs keep no nix cache** and substitute the dev shell from the binary caches: a
  store of their own was a second ~1.5 GB entry. Letting several jobs save the same
  key means they race for it — and the loser does not fail, it does the
  whole job first (garbage-collect the store, tar all of `/nix`) and only then
  discovers the key is taken. One writer avoids that work entirely, since the
  action's garbage collection only runs on the save path.
- `purge` is deliberately unset. GitHub already evicts caches LRU past the
  budget and drops entries untouched for 7 days, so purging is a racier version
  of what the platform does for free.

A PR that changes `flake.lock` pays a cold shell build once, and master
repopulates the cache on merge.

**The Bazel cache** (`bazel.yml`, Ubuntu 24.04 x86_64) has a retention of its own, because
each entry is a multi-GB tarball. It caches downloads only, not
build outputs:

| | |
|---|---|
| Key | `bazel-v1-<os>-<arch>-<ImageOS>-<hash of MODULE.bazel, .bazelversion, .bazelrc, Cargo.lock>-<run id>` (e.g. `bazel-v1-Linux-X64-ubuntu24-…`; the C/C++ toolchain is Bazel's, pinned by checksum in the hashed `MODULE.bazel`, #1369); restored by that prefix without the run id, then by `bazel-v1-<os>-<arch>-<ImageOS>-` |
| Holds | Bazel's `--repository_cache` only (downloads: `--config=ci` turns the repo contents cache off). No `--disk_cache`: `--config=ci` turns it off, since a second copy of every output does not fit the runner, the 4 GB ceiling is below a full build's working set, and Bazel 9.3.3 writes a disk cache even under `--noremote_upload_local_results`, so a PR cannot read one without filling it |
| Writer | the `Bazel cache` job on a push to `master` only (`actions/cache/save`); it builds nothing and fetches what every target needs (`bazel build --nobuild //...`), since a job that builds reads only what its own targets need. Every other job, on pull requests and dispatches too, restores (`actions/cache/restore`) and never saves, so no PR entry competes for the budget |
| Trim | a marker is written before the fetch; afterwards `scripts/bazel-cache.ts prune` deletes every repository-cache file older than it — what the fetch neither read nor wrote. A repository-cache hit bumps the download it reads (measured, skill lesson 83), so nothing a later run needs is lost. A failed fetch saves nothing and the previous entry stays |
| Ceiling | `BAZEL_CACHE_MAX_GB` (4), counting the trimmed repository cache; above it the save is skipped with a warning naming the size |
| Retention | after a save, the `Bazel cache retention` job runs `scripts/bazel-cache.ts retention`: of the `master` entries with this os/arch/image prefix it keeps the newest, and it deletes any `bazel-v1-` entry on another ref. Nothing outside `bazel-v1-` is touched |
| GitHub's own rules | an entry unread for 7 days is removed (a quiet `master` cools the cache; the next push rebuilds it); past the repository limit GitHub evicts by last access |

Steady state is one entry per os/arch of at most 4 GB. The operator chose
(2026-12-25) to keep the 4 GB ceiling and the 10 GB limit; raising the limit is a
repository-admin setting (usage beyond 10 GB is billed).

Runners guarantee only ~14 GB of disk, so each Rust job deletes the preinstalled
dotnet/android/ghc toolchains first, and CI keeps no disk cache of build outputs
(`common:ci --disk_cache=`): a second copy of every output filled a runner's
disk. A failing test still reports its `file:line` — panic and assertion
locations are compiled in, not read from debuginfo.

`webrtc-sys` links LiveKit's prebuilt libwebrtc (~150 MB per architecture); Bazel
pins the four host archives itself, by SHA-256, in `bazel/libwebrtc.bzl` — no
workflow downloads or caches it.

## Making the checks required

CI reports status but does not block merges until a ruleset says so. The
`master` ruleset requires these contexts:

- `Rust lint`
- `Rust tests`
- `Rust build`
- `Generated code`
- `Web lint`
- `Web build`
- `Web tests`
- `E2E tests`

It requires none of the other web checks ([Web checks](#web-checks)). **Proposed next:** `Web component tests`
(`bazel-web.yml`), the one fixed-name result of the four `Web test shard i of 4` jobs; it exists so the browser tests
can be required at all, and whether to require it is the operator's call. The check `Release build` is
new, and not required until it has proven stable.

`Storybook build` is not required. `Rust lint` and `Rust tests` come from the Bazel workflow
([Bazel check](#bazel-check)).

Do **not** add `VM boot control` or `Cloudinit VM boot` to that list yet — they
are still being proven out, and a required check that flakes on QEMU would block
every merge.

`Generated code` was red the moment it was added, on inherited drift no PR
introduced: `packages/tddy-rust-typescript-tests/gen` was a subset frozen at some
past point — 19 files the protos generate had never been committed and four more
were stale, `connection_pb.ts` among them — and `codex_oauth_pb.ts` had outlived
the `.proto` that produced it in two packages. Both were settled here rather than
excluded: the stale directories were regenerated through this script's own `write`
mode, and the two orphans deleted. `packages/tddy-web/src/gen/sandbox_pb.ts` was
the find that justified the gate — `sandbox.proto` gained `in_jail_tool_request`
and `in_jail_tool_response` and the committed TypeScript predated them, silently.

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
          { "context": "Generated code" },
          { "context": "Web lint" },
          { "context": "Web build" },
          { "context": "Web tests" },
          { "context": "E2E tests" }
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

A draft PR does not build. `ci.yml`, `bazel.yml` and `vm-tests.yml` start with a `gate` job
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
`write` bar as [Automerge](#automerge)), dispatches `ci.yml`, `bazel.yml` and `vm-tests.yml`, in
that order (the last one only while it is [switched on](#vm-tests-separate-workflow)), on the PR's head branch and reacts 🚀 (😕 on failure). The dispatched runs' check runs attach to the head commit, where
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
- **The dispatch runs the branch's own workflows.** A branch cut before the gate existed has no
  `gate` job in its copy, so a forced build there skips everything. Rebase it to get the current
  workflows.
- **Forks cannot be force-built** — a dispatch needs a branch in this repo. Mark the PR ready.

The same [`issue_comment` trap](#two-traps-in-the-implementation) as automerge applies:
`forcebuild.yml` runs from `master`, so changing it on a branch changes nothing until it merges.

## Automerge

### Land with `gh pr merge --auto`, not with the comment

```bash
gh pr merge <N> --auto --squash
gh pr view <N> --json state,autoMergeRequest   # MERGED, or autoMergeRequest is set
```

**A PR that `#automerge` merges gets no run on `master`.** The workflow acts with `GITHUB_TOKEN`, so GitHub makes the
merge as `github-actions`, and it starts no workflow for what that token pushes. #1451 and #1454 landed that way
without a Bazel run on `master`. The command merges under your own login, and the run starts.

The change is not lost for good: the next push to `master` that does start a run is compared with the last commit whose
run passed. Until then nothing has tested it on `master`.

**After marking a draft ready, wait until its new run has started** (about 25 seconds), then run the command. It merges
at once when GitHub sees nothing to wait for, and until then GitHub sees the draft's skipped checks, which it takes as
passed.

### The comments

Three comment triggers, handled by `.github/workflows/automerge.yml`:

| Comment | Effect | Reaction |
|---------|--------|----------|
| `#automerge` | Merge — squashed — as soon as the required checks pass | 🚀 |
| `#automerge-cancel` | Disarm it again | 👀 |
| `#forcemerge` | Merge **now**, past red or still-running checks | 🎉 |

**`#automerge` works only on a standalone PR whose base is `master`.** It cannot land a PR
that is a member of a registered `gh stack` — see
[Registered stacks: `#automerge` does not apply](#registered-stacks-automerge-does-not-apply)
below. A stack lands with `gh stack merge`.

**What counts as passed for `#automerge`:** the last run of every required check on the current head *succeeded*
(`scripts/automerge.ts`). Then the PR is merged at once; in every other case auto-merge is armed. A skipped check has
not passed. A draft's checks are skipped, and they stay the last ones of their name while the run that starts when the
PR is marked ready still compiles. If GitHub takes them as passed and so has nothing to wait for, the script asks
again for up to four minutes, and never merges on them.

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
So `scripts/automerge.ts` reads the ruleset's required checks and the last run of
each on the head. Not `gh pr checks --required` either: it takes a skipped check
as passed.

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
| Standalone, base `master` (not in any registered stack) | `gh pr merge <N> --auto --squash` |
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
