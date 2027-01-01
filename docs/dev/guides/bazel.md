# Bazel build of the Rust crates

Bazel builds all of the Rust in this repository, on hosts and in CI; nothing builds it with cargo. **Bazel builds the shipped command-line binaries** — in
`./release`, the `Rust build` CI job and the fixtures of the web suites that need Rust ([§ Building binaries](#building-binaries)) —
and **the developer commands**: `./test`, `./verify`, the binaries `./web-dev`, `./desktop-dev` and
`./run-index-daemon` start, and `./snapshot-mode build-local`
([§ Tests and launchers](#tests-and-launchers)) — **including the Tauri application itself**: the
production binary `tddy-desktop-production` (set `desktop`) and the development binary
`./desktop-dev` starts are Bazel targets, and `scripts/bundle-desktop.sh` wraps the production
binary in the installable bundles ([§ The desktop application](#the-desktop-application)). Bazel lints
too ([§ Lint](#lint)), and the required `Rust tests` and `Rust lint` checks are its
([§ CI](#ci)). `Cargo.toml` and `Cargo.lock` stay the source of the crate graph (crate_universe reads
them). Bazel needs no nix shell.

**The web packages are on it**: every one of them builds, type-checks and tests with Bazel
and the dashboard bundle is a Bazel target too ([§ The web packages](#the-web-packages)).

Writing a crate's `BUILD.bazel`, and every lesson learned doing it, is the
[`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) skill. This guide is the
reference for what is in place.

## Install

Bazel is run through **bazelisk**, which downloads the version in `.bazelversion` (9.3.3). Any bazelisk
works with the acceptance runner, which passes the version explicitly. Run by hand, a bazelisk older than
**1.20** does not read `.bazelversion` in a `MODULE.bazel`-only workspace and runs the newest Bazel
instead; upgrade it, or prefix `USE_BAZEL_VERSION=$(cat .bazelversion)`.

Nothing else is installed by hand: rules_rust downloads the Rust toolchain (rustc **1.94.1**, the
version the nix shell resolves), Linux uses a hermetic Clang + Debian Bullseye sysroot toolchain via
`bazel_cc_hermetic` (`common:linux --repo_env=BAZEL_DO_NOT_DETECT_CPP_TOOLCHAIN=1`, no host `clang-21`,
`libpipewire-0.3-dev`, `libspa-0.2-dev`, `libglib2.0-dev`, or `pkg-config` needed), and macOS uses the
host's Xcode / Command Line Tools clang (for Apple frameworks and `-ObjC`).

## Building binaries

`bazel/binaries.tsv` is the one table of the binaries this repository builds: the Cargo name, the Bazel label and
the sets each belongs to (`release`: what `./release` leaves; `dist`: what `./install` ships plus the supervisor;
`dev`: what a development stack starts; `fixtures`: what tests start). `scripts/bazel-bins.sh` builds from it and
stages the result:

```
scripts/bazel-bins.sh --profile release --set release --out target/release
scripts/bazel-bins.sh --profile release --set release --set desktop --web-dist packages/tddy-web/dist --out target/release  # what ./release --desktop runs: one build
scripts/bazel-bins.sh --profile debug --bin tddy-coder --bin examples/echo_server --out target/debug
```

`release` is `bazel build -c opt`. Each output is **copied**, mode 755, to its Cargo name, so `./install`,
`publish.sh`, the dev configs and the test fixtures read `target/<profile>` as before. A symlink would not do:
on Linux `current_exe()` resolves it into Bazel's output tree, where a binary has no siblings. A binary that has
not changed is left in place, so a process started from it can still start itself again. The script runs
Bazel through `scripts/bazel-run.sh` (empty environment, no nix, the committed version); `TDDY_BAZEL` names a
`bazel` or `bazelisk` kept off that `PATH`. It needs neither nix nor bun. To add a shipped binary, add its row.

The binaries link against the Bullseye sysroot and the system loader: no nix store path, no RPATH, nothing to
`patchelf` and no loader closure to ship (the Snapshot package jobs hold them to this with
`scripts/check-portable-binary.sh`). `-c opt` matches cargo's release profile (this workspace sets no
`[profile.release]`): optimisation level 3, no debuginfo, unwinding panics, no LTO.

What differs from a binary cargo builds, and matters to product code:

- **There is no source tree at run time.** `CARGO_MANIFEST_DIR` names a directory of the build sandbox. Embed a
  file with `include_str!` / `include_dir!`; never read it through that path.
- **`CARGO_PKG_NAME` is the target's name** (`bin-tddy-coder`), so a clap command that prints a version needs an
  explicit `name`.
- **Features are the union `crate_features` lists**, test-support features included, as a workspace-wide build resolves them.

## Tests and launchers

`./test` and `./verify` call `scripts/bazel-test.sh`, which takes cargo's arguments:

| Command | What Bazel runs |
|---|---|
| `./test` , `./verify` | `//...` |
| `./test -p <pkg>` (repeatable) | `//<its Bazel package>:all` (`scripts/bazel-package.sh` reads it from the manifests) |
| `./test -p <pkg> --test <name>` | `:test-<name>`; with several `-p` or none, in the packages that have `tests/<name>.rs` |
| `./test -p <pkg> --lib` | `:<pkg>-unit` |
| `./test -- <name>` or `./test <name>` | the same targets, with `--test_arg=<name>` |
| `./test -- --ignored`, `--nocapture`, `--exact`, `--test-threads=1`, … | `--test_arg` for each |

- Every call is one `bazel test --keep_going --test_output=all --test_tag_filters=-nonhermetic`, written to
  `.verify-result.txt`; the exit status is Bazel's. A name that matched no test anywhere fails, because Bazel passes a
  test binary that was told to run nothing. A test that matched and is `#[ignore]`d counts as matched.
- **What it leaves out**: targets tagged `nonhermetic` (run them by label with their `--config`,
  [§ Non-hermetic tests](#non-hermetic-tests)) and the files a `BUILD.bazel` lists in `excluded_tests`, which have no
  target. `--test` naming one fails, and says which of the two it is, with the `--config` command for the first. A test
  name that only those hold matches nothing.
- Tests run in parallel, as on CI; cargo's `./test` passed `--test-threads=1`. An unchanged target that passed is
  reported `(cached)`, with its log, and the last line says how many ran (`Executed 0 out of 6 tests`).
  `scripts/bazel-run.sh test --nocache_test_results <label>` runs one again. `RUST_LOG` and `RUST_BACKTRACE` reach the
  tests; other variables of the shell do not.
- No nix and no cargo: `TDDY_BAZEL` names a launcher kept off the default `PATH`.

### One process per test

Every Rust test that `tddy_rust_crate` declares runs in a process of its own. `.bazelrc` puts
`//bazel/test_runner` in front of every test (`build --run_under`), and the macro marks its tests with
`TDDY_PROCESS_PER_TEST=1`; anything unmarked runs as it is. The runner prints what libtest prints. A test that crashes
or exits early fails alone, and the log says how its process ended.

- **`#[serial]` orders nothing here**: it is a lock inside one process. Tests that share something outside their process
  (a port, a named server, a fixed path) take turns with `per_test_attrs = {"tests/<name>.rs": {"args":
  ["--test-threads=1"]}}` in their `BUILD.bazel`, with the reason beside it.
- **Options**: name filters, `--exact`, `--skip`, `--ignored`, `--include-ignored`, `--test-threads`, `--nocapture`,
  `--show-output`, `--color` and `--list`. Any other option is refused.
- **To compare with libtest's one process**, put something else in front:
  `scripts/bazel-run.sh test --run_under=/usr/bin/env //packages/<pkg>:all`. Bazel refuses an empty `--run_under=`, and
  `--test_env` cannot take the mark away.

`./web-dev`, `./desktop-dev` and `./run-index-daemon` stage what they start into `target/debug` with
`scripts/bazel-bins.sh`: `./web-dev` builds `BUILD_TARGETS` (binary names of `bazel/binaries.tsv`, or Cargo
packages) and `--build` adds the `dev` set, `./desktop-dev` builds the `dev` set plus
`//packages/tddy-desktop/src-tauri:bin-tddy-desktop` (`--label`, the development application binary
itself), and `./run-index-daemon` builds
`tddy-index-daemon` (with `tddy-tools` under `--warm`). The daemon and Vite still run
in the nix dev shell. `./claude-sandbox` stages `tddy-sandbox-app`, `tddy-tools` and `tddy-sandbox-runner` into
`target/debug`, or `target/release` with `--release`.

In a [snapshot-mode worktree](ci.md#snapshot-only-worktree-mode), `scripts/bazel-run.sh` and
`scripts/bazel-acceptance.sh` refuse with the same error as cargo.

## Lint

```bash
scripts/bazel-lint.sh                             # clippy and rustfmt over everything
scripts/bazel-lint.sh //packages/tddy-core/...    # over part of it
scripts/bazel-lint.sh --canaries                  # only prove that the lint can fail
scripts/bazel-lint.sh --fix-format [<label>...]   # rewrite the formatting, then lint
scripts/bazel-lint.sh --list-uncovered            # the files clippy cannot see (no Bazel run)
```

`.bazelrc` defines the two configs the script builds with: `lint` (the clippy aspect, `-Dwarnings`) and `format`
(the rustfmt aspect). The `Rust lint` check runs the same two configs over the changed crates, in one command with
their tests, after `--canaries` ([ci.md § Bazel check](ci.md#bazel-check)).

**A lint by hand can pass while checking nothing.** An aspect's checks are outputs of their own. Without
`--output_groups=clippy_checks` (or `rustfmt_checks`) Bazel applies the aspect, never runs the tool, and reports
success. Passing any `clippy_flags` replaces the aspect's default `-Dwarnings`. So use the script, which guards
against each way of passing on nothing:

- **Canaries.** `tools/lint-canary` holds one violation each, listed in `canaries.txt`: a rustc warning in a
  library, a warning only clippy raises, one in a test, one in `cfg(target_os)` code, and an unformatted file.
  Each is linted alone first and must be rejected for that one finding.
- **No wildcard build.** The script builds the Rust rules `bazel cquery` lists, the canaries apart. `//...` skips
  `manual` targets, and every `cargo_build_script`'s binary is one.
- **Targets this host cannot build** (`target_compatible_with`) are named and left out. Bazel skips them and
  reports success, so a run that can build none of its targets fails.
- **Skipping tags.** rules_rust's aspects pass over a target tagged `no-clippy`, `no-lint`, `no-rustfmt` or
  `no-format`. `scripts/bazel-lint.test.ts` fails on such a tag.
- **rustfmt over the crate roots.** A run over everything also format-checks every workspace member's
  `tests/*.rs`, `examples/*.rs`, `benches/*.rs` and `build.rs`, following their modules, so a test file no target
  declares is checked too.

`--fix-format` rewrites the `srcs` of the targets, not the files they only hold as data. `tests/fixtures/` is such
data: it is left out of the test targets' `srcs`, and rustfmt does not format it either. Do not use
`@rules_rust//:rustfmt` here: it rewrites data too.

**Not linted:**

- Files no target declares: the `excluded_tests` of the BUILD files, and support modules only they reach. The run
  prints the count. `scripts/bazel-lint.test.ts` holds a ceiling per package.
- Code for another platform (`cfg(target_os = "macos")`, `windows`): a Linux lint compiles it empty,
  and CI lints on Linux only.

rustfmt is the one `rules_rust` pins (a dated nightly).

A binary with `#[cfg(test)]` code is named in `bin_unit_tests`, or nothing compiles those tests.

## Files

| File | What it holds |
|---|---|
| `.bazelversion` | The Bazel version bazelisk runs |
| `MODULE.bazel` | rules_rust, the Rust toolchain, `toolchains_protoc` (prebuilt protoc), crate_universe resolving `Cargo.lock`, and Aspect's `rules_js` and `rules_ts` with TypeScript and the bun the web packages' tests run with |
| `.bazelrc` | Strict action env, the shared caches, no convenience symlinks, `try-import user.bazelrc` |
| `REPO.bazel` | Directories Bazel never loads: `target`, `node_modules`, `.worktrees`, nix profiles, `tmp` |
| `BUILD.bazel` (root) | Exports `Cargo.toml` and `Cargo.lock` to crate_universe |
| `bazel/rust.bzl` | The `tddy_rust_crate` macro |
| `bazel/web.bzl` | The `tddy_web_package`, `tddy_component_tests` and `tddy_storybook_specs` macros and the `tddy_web_bundle` rule ([§ The web packages](#the-web-packages)) |
| `bazel/web-bundle-driver.mjs`, `//bazel:web-bundle-driver` | The driver the bundle action runs: Vite, the build id from the sources ([§ The web packages](#the-web-packages)) |
| `bazel/web-component-driver.mjs`, `//bazel:web-component-driver` | The driver one component test, or the Storybook specs, run: one Cypress process for the specs ([§ The web packages](#the-web-packages)) |
| `scripts/bazel-web-dist.sh`, `scripts/bazel-stage-lib.sh` | Build the bundle alone and stage a writable copy where `./install` and the packaging read it; the library holds the staging and the reading of a build's reported paths that `scripts/bazel-bins.sh --web-dist` shares |
| `pnpm-lock.yaml`, `scripts/web-lockfile.ts` | The lock Bazel reads the npm packages from, and the script that derives it from `bun.lock` and checks the two |
| `scripts/web-install-scripts.json` | The npm packages that have an install script, and how each is covered |
| `scripts/bazel-host-registry.sh` | Writes the npm registry of a host ([§ The npm registry of a host](#the-npm-registry-of-a-host)) |
| `bazel/binaries.tsv`, `scripts/bazel-bins.sh` | The shipped binaries and the script that builds and stages them |
| `scripts/bazel-test.sh`, `scripts/bazel-package.sh` | `./test` with cargo's arguments; the Bazel package of a Cargo package |
| `.github/actions/bazel-setup` | What a CI job that builds binaries needs: `pkg-config`, the Bazel cache, the `ci` config |
| `bazel/protoc.bzl`, `//bazel:protoc` | The protoc file of the registered proto toolchain, for build scripts |
| `bazel/linux_desktop_sysroot.bzl`, `bazel/linux-desktop-packages.json` | `tddy-desktop`'s own Linux sysroot ([The desktop sysroot](#the-desktop-sysroot)) |
| `bazel/linux_sysroot.bzl`, `//bazel:linux_sysroot` | Pinned Debian Bullseye sysroot (`libpipewire-0.3`, `libspa-0.2`, `libxcb`, `libX11`, `libglib-2.0`, `libEGL`, `libgbm`, `libwayland-*`) for Linux build scripts (empty on macOS) |
| `bazel/libclang.bzl`, `//bazel:libclang` | Pinned Debian Bullseye `libclang1-11` `.deb` bundle for `bindgen` on Linux (pure Python stdlib extractor; empty on macOS) |
| `packages/<crate>/BUILD.bazel` | One call to `tddy_rust_crate` per Rust crate on Bazel; `tddy_web_package` for a web package |
| `bazel/acceptance/<node>.txt` | The labels each `#bazel-rust` PR made build and pass |
| `scripts/bazel-acceptance.sh` | Checks acceptance lists outside nix |
| `scripts/bazel-affected.ts` | Selects the changed Rust code and what depends on it, for the `Bazel` checks ([§ CI](#ci)) |
| `.github/workflows/bazel.yml` | The `Bazel` checks: `master` pushes, manual dispatches, and every ready pull request |
| `.github/workflows/bazel-web.yml` | The `Web tests` check ([ci.md § Web tests](ci.md#web-tests)) |

Bazel files are always named `BUILD.bazel`: macOS is case-insensitive, so a `BUILD` file would collide
with a `build/` directory (`packages/tddy-service/build/` exists).

## Third-party crates

`crate.from_cargo` resolves the third-party crates from the real `Cargo.lock`, so Bazel cannot drift
from cargo, and no `cargo-bazel-lock.json` is kept. Its `manifests` list holds only the workspace root
`//:Cargo.toml`: crate_universe finds every member through it and re-resolves when any member's
manifest changes, so moving a crate onto Bazel needs no `MODULE.bazel` change. Only the four host
triples (aarch64/x86_64 × darwin/linux) are resolved.

`all_crate_deps()` inside the macro reads the calling package's manifest, so a `BUILD.bazel` lists only
**workspace** dependencies, by label.

## Adding or upgrading a crate

**What to edit.** Dependency declarations live in the member's `Cargo.toml` (`[dependencies]`,
`[dev-dependencies]`, `[build-dependencies]`) because crate_universe reads them — they're Bazel inputs, not a
second build system. `MODULE.bazel` stays as it is: the root manifest is crate_universe's only input, and it finds
every member through it. Edit `MODULE.bazel` only when the crate's build script needs something the sandbox
does not provide (a host tool, a pinned archive, a patch): the `crate.annotation` calls already there are the
pattern, and each carries the reason.

**Never run cargo, and never hand-edit `Cargo.lock` to fix a build.** Bring it up to date through Bazel,
after any `Cargo.toml` dependency change, and commit the result in the same commit:

```bash
scripts/bazel-run.sh run --run_under=/usr/bin/env //:crates_repin
```

That is crate_universe's repin, wired up as a runnable target. The pinned rules_rust (0.75.0) generates no
repin target for a `crate.from_cargo` workspace — there is no `@crates//:repin`; the runnable
`crates_vendor -- --repin` form belongs to vendored mode, which this workspace does not use. What the
extension does expose is `CARGO_BAZEL_REPIN`, which the root `BUILD.bazel`'s `//:crates_repin`
([scripts/crates-repin.sh](../../../scripts/crates-repin.sh)) passes as `--repo_env` to a fetch of
`@crates//:all` (Bazel 9 has no `sync` command): with it set, crate_universe splices the workspace again,
re-resolves it, and — `skip_cargo_lockfile_overwrite` being unset — writes the resolved lock back over the
checked-in `Cargo.lock`. The `--run_under=/usr/bin/env` keeps `.bazelrc`'s per-test runner, which expects a
libtest binary, out of the way. Cargo is touched only inside that Bazel fetch, never by hand.

The default repin value (`1`, i.e. `workspace`) re-resolves the workspace as the manifests now stand, so a
lock file already in step comes back byte-identical. Pass another value after `--` only when you mean it:
`eager` additionally takes every dependency to the newest version its requirement allows, and
`<name>` or `<name>@<version>` pins one package. A lock file that lags the manifests does not fail the
build — crate_universe resolves what the copy lacks in a workspace of its own — it only makes two builds of
one commit differ, and says nothing, which is why the updated lock belongs in the same commit.

**Check the lock file**, in under a second:

```bash
bun scripts/cargo-lock.ts     # prints what Cargo.lock is missing or still holds
```

It compares every workspace member with its entry and every entry with the ones it names, and CI runs it
(`scripts/cargo-lock.test.ts`). It does not resolve: an optional dependency of a third-party crate that a new feature
switches on goes unseen. Then build; the first Bazel command after a manifest or lock change resolves again, which takes
minutes:

```bash
scripts/bazel-run.sh build //packages/<pkg>:all
ls "$(scripts/bazel-run.sh info output_base)/external/rules_rust++crate+crates" | grep <crate>   # the version it picked
```

A version there that `Cargo.lock` does not name is one the lock file is missing. rust-analyzer reads the same two files.

## Caches shared by every worktree

`.bazelrc` points every worktree on the host at the same two caches under `~/.cache`:

- `--repository_cache=~/.cache/bazel-repository-cache` — every download (the Rust toolchain, each
  `.crate` archive), keyed by checksum. A new worktree fetches nothing from the network. Bazel also keeps
  its repo contents cache in it (`contents/`, the *extracted* toolchain and crates, ~2 GB with the
  tddy-fs set), so a new worktree does not even re-extract them.
- `--disk_cache=~/.cache/bazel-disk-cache` — action outputs and test results. A second worktree reuses
  the first one's compiled crates. It is collected **by age and size**: an entry unused for **2 days**
  goes, and beyond **20 GB** the least recently used ones go first
  (`--experimental_disk_cache_gc_max_age`, `--experimental_disk_cache_gc_max_size`).

Each worktree still has its own **output base**, 10–65 GB, under
`~/.cache/bazel/_bazel_$USER/<hash>` (`~/Library/Caches/bazel/…` on macOS). After a host toolchain
upgrade (Xcode/CLT), delete `~/.cache/bazel-disk-cache`.

### Keeping them from filling the disk

`scripts/bazel-cache-gc.sh` deletes what nobody needs. The worst case is a cache miss: the next build
runs the action again.

| Command | Deletes |
|---|---|
| `release <worktree>` | the output base of a worktree that was removed or cleared (absolute path). Its idle Bazel server is stopped first; the output base of a running build is kept |
| `sweep` | every output base whose workspace is gone and which no Bazel server uses. An existing worktree's is never touched |
| `trim` | disk-cache entries unused for longer than the maximum age; when the cache is over its size limit, also the least recently used ones, down to what the last 10 minutes used. Between two trims the cache can go over the limit; the daemon trims every hour |
| `gc` | `sweep`, then `trim` |
| `watch` | `gc` every five minutes, until stopped |

| Setting | Default | Meaning |
|---|---|---|
| `TDDY_BAZEL_DISK_CACHE_MAX_AGE_HOURS` | `48` | the disk cache's maximum age |
| `TDDY_BAZEL_DISK_CACHE_MAX_SIZE_MB` | `20480` | the disk cache's size limit, the 20 GB of `.bazelrc` |
| `TDDY_BAZEL_FREE_DISK_FLOOR_GB` | `20` | emergency backstop: with less than this free, `trim` keeps only what the last 10 minutes used. `0` turns it off |
| `TDDY_BAZEL_DISK_CACHE` | `~/.cache/bazel-disk-cache` | the disk cache to trim, when `user.bazelrc` moves it |

Who runs it:

- **The daemon** runs `release` after every worktree delete or clear, and after a session delete or close
  that removes a worktree, on the machine that holds the worktree: its own host, another OS user's
  account, or a session target. It also runs `gc` every hour on its own host.
- **You, or a skill**, run `release` after a plain `git worktree remove`, which the daemon never sees.
- **A streak or an orchestrator** keeps `watch` running where the workers build. Bazel's own collection
  runs only while a server is idle, and with agents building in parallel none is. A session target runs
  no daemon either, so there `watch` is the only thing that trims.

An orphan whose Bazel server is still up is kept until the server exits, at most 3 hours after its last
build. An output base outside Bazel's default place (`--output_user_root`, `--output_base`) is not
found. The repository cache is never touched.

### A `~/.bazelrc` overrides the repository's

Bazel reads `~/.bazelrc` **after** the workspace `.bazelrc`, so a host-wide `build --repository_cache=…`
wins over the shared cache above, and a `startup --macos_qos_class=utility` runs the server at
background priority. The acceptance runner passes `--nohome_rc`, so its result depends on the
repository's `.bazelrc` alone. Run by hand, use `bazel --nohome_rc …` for the same behaviour.

## The web packages

`tddy_web_package` (`bazel/web.bzl`) declares the targets of one web package. Each has the tag `web`, which the
Rust checks leave out and the check [`Web tests`](ci.md#web-tests) selects. The Rust checks also leave out the links
of npm packages below `node_modules`, which carry no tag.

Bazel is the only thing that builds and tests the web packages on CI. Run one package's unit tests with
`scripts/bazel-run.sh test //packages/tddy-ui-web:unit`. The dev servers and a single Cypress spec in a window
run with bun, after `bun install`.

- **`:types`** type-checks the sources and holds only `.d.ts` files. A type error fails the build. A package compiles
  against the `:types` of the packages in its `deps`, never against their code.
- **`:types_tests`** type-checks the tests, stories and Cypress specs. `tests_not_type_checked` names the backlog entry of
  a package that is not clean yet.
- **`:types_configs`**, in a package with component tests, type-checks `cypress.config.ts`, `vite.config.ts`, what
  they import from the package by a relative path, and the files `config_srcs` of `tddy_component_tests` names
  (tddy-web: the Playwright config and specs). These files run in Node, so they get Node's ambient types (through
  `@types/bun`) and no browser library. `config_npm` names what only they import. Every type check has the tag
  `types`, by which the check `Web lint` finds it.
- **`:code`** holds the sources, the styles and a `package.json` that names the `.d.ts` of each export. Only its own
  package, `tddy-web` and `tddy-storybook` may name it.
- **`:code_for_tests`** is the same code, `testonly`: how the code of one package reaches the tests of another.
- **`:unit`** runs the tests with the bun that `MODULE.bazel` pins, and fails when a test file did not run. What only
  the tests need goes into `test_deps`, `npm_test_deps` and `test_data`, so that `:code` does not hand it on.

`tddy_component_tests` (also `bazel/web.bzl`) declares one component test per group of the package's
Cypress specs (`component-<n>`, [ci.md § Web checks](ci.md#web-checks)). One group is one Cypress
process: it starts Vite and the browser once and runs up to ten specs, through the driver
`bazel/web-component-driver.mjs`, which gives the run its own profile and cache folder below
`TEST_TMPDIR`, a port it holds for the whole run (`bazel/web-component-port.mjs`), its own Xvfb display on
Linux (when there is no display), no retries, and one JUnit file with a suite per spec; it fails when a test failed, or a spec of the group
did not run or ran zero tests. Every run has the environment the packages' `cypress:component` scripts
set (`CYPRESS_DISABLE_REACT_COMPILER=1` and the Electron flags). A group's spec, support and config
files reach the test through a `js_library` of their own (`component-<n>_files`): the tag
`block-network`, which the test carries, also marks the copy actions of the target that has it, and
those would conflict with the copies `:code` makes of the same files. A group takes the package's
spec files of that group, the cypress support, the two configs, the `:code_for_tests` of the package
and of the packages in `deps` (with the node_modules links the imports resolve through), and the npm
packages the Vite config and the specs resolve. `scripts/web-component-groups.ts` cuts the specs with
the same group size (ten; `scripts/bazel-web-cluster.test.ts` keeps the two equal) and deals the
groups to the shards of `Web test shard`. The Cypress program is the one of `MODULE.bazel`
(`aspect_rules_cypress`, with the checksum of each platform given by hand). Every target carries the
tags `web` and `component`; the check `Web tests` leaves them out.

`tddy_storybook_specs` (also `bazel/web.bzl`) declares one test that runs a package's end-to-end specs against the
built Storybook: `//packages/tddy-web:storybook-specs` ([ci.md § Web checks](ci.md#web-checks)). The Storybook is in
its `data`, built by its own action. The same driver runs it: with `STORYBOOK_STATIC` set it serves that directory on
127.0.0.1, on a port the kernel hands out, passes the address to Cypress as `baseUrl`, and runs the specs as
end-to-end specs with the package's `cypress.storybook.config.ts`. It carries the tags `web` and `component`, as a
component group does, and `scripts/web-component-groups.ts` deals it to a shard.

**Tests that start a Rust program** name it as an input, so Bazel builds it from the same checkout, and carry the tag
`web-rust`, which the checks of `bazel-web.yml` leave out of their tests and of their builds.
`scripts/bazel-web-rust.sh` runs them, all built with `-c opt`; the check
[`Web tests with Rust programs`](ci.md#what-runs-today) uses it.

- A component test takes `data`, `env` and `tags`: the program in `data`, its path in `env` as `$(rootpath …)`.
  With the tag `requires-network` it is not tagged `block-network`, so it reaches a server on the host's loopback.
  tddy-livekit-rpc-web finds the echo server through `TDDY_ECHO_SERVER` and the LiveKit server through
  `LIVEKIT_TESTKIT_WS_URL`.
- `:unit` takes `unit_paths`, an environment variable per target that makes one file or directory, and `unit_tags`.
  tddy-rust-typescript-tests finds `tddy-coder` and the dashboard bundle through `TDDY_CODER_BIN` and
  `TDDY_WEB_BUNDLE`. Its sources are `gen/` (`source_dirs`).

Ten specs in a group is a measured choice: the 25 specs of tddy-hosts-web, one group at a time, on a shared
16-core host with a load of 30 to 40.

| Specs in a group | Groups | All groups | Longest group |
|---|---|---|---|
| 5 | 5 | 284 s | 58 s |
| 10 | 3 | 261 s | 114 s |
| 25 | 1 | 212 s | 210 s |

One changed spec repeats its whole group, so large groups cost more on a small change, and small ones start Vite
and the browser more often. Five and ten are equal within the noise.

`tddy_web_bundle` (also `bazel/web.bzl`) builds the dashboard bundle as one target,
`//packages/tddy-web:dist`. It runs Vite once, as one action with declared inputs, under the Node that
rules_js brings (the driver, `bazel/web-bundle-driver.mjs`), and gives one output directory. The target is
public and tagged `web`: never `manual`, never incompatible, so it builds on every checkout.

- **Its inputs are declared**: the `:code` of tddy-web and of every web package its sources reach, directly
  or not — `:code` does not hand on the `:code` of others, so each is named, and a missing one fails the
  build rather than shrink the bundle — the entry document, the Vite config and what it imports from
  outside the packages, and the node_modules links the build tools need that the packages' `:code` does
  not carry. The React compiler stays on, and `NODE_ENV` is production.
- **Its build id is a hash of the sources.** The driver serves `src/buildId.ts` itself: the first 12 hex
  digits of a SHA-256 over the declared source files, in sorted order, by path in the repository and
  content. The same sources give the same bundle on every platform and in both compilation modes; nothing
  in the bundle holds a time, a random value or a path of the build host. In the checkout `buildId.ts` holds
  `development`, which the dev server and the tests show; `bun run build` serves the module with the time of
  the build (`packages/tddy-web/vite.build.config.ts`). No build writes the file.
- **Vite works in the staged tree only.** The driver gives it a copy of the config inside that tree: Vite
  resolves a config to its real place, and the aliases in it would pull sources in from the output tree and
  bundle them a second time. The driver also has Vite resolve a package that several web packages link to
  one copy, when all of them link the same version. `:code` carries each package's `tsconfig.json`, because
  Vite compiles a TypeScript file with the options of the nearest one.
- **The production desktop app embeds it.** `tddy-desktop-production-lib` names `//packages/tddy-web:dist`
  in its `compile_data`. The bundle is a generated directory, so rules_rust stages the whole compile under
  bazel-out and `CARGO_MANIFEST_DIR` names that directory — where tauri.conf.json's `frontendDist`
  (`../../tddy-web/dist`) finds the bundle. The production targets stay `manual`, and no Rust check builds
  the bundle: `scripts/bazel-affected.ts` leaves every target that reaches a `web`-tagged target out of
  what the Rust checks select.
- **The releases take it from the same build.** `./release` (unless `--headless`) and, through it, `publish.sh --build` stage it
  from the one Bazel build `./release` makes (`scripts/bazel-bins.sh --web-dist packages/tddy-web/dist`; the bundle
  and the application are targets of the same invocation, which orders them, and the output paths are read from its
  `--show_result` text, pinned by `scripts/bazel-bins.test.ts`'s sample — no cquery follows). `scripts/bazel-web-dist.sh`
  is the same build of the bundle alone, for the CI jobs that package it, and the release run's build job builds
  `//packages/tddy-web:dist` beside the binaries and uploads it as the `tddy-web-dist` artifact the
  packaging jobs and the publisher read.

`tddy_storybook_bundle` (also `bazel/web.bzl`) builds the static Storybook,
`//packages/tddy-storybook:static`: one action with declared inputs and one output directory, through the driver
`packages/tddy-storybook/bundle/driver.mjs`, which runs Storybook's own `build`.

- **Its inputs are declared**: the `:code` of tddy-storybook and of every web package the stories reach, directly
  or not, the story files, `.storybook/`, what the config imports from outside the package, and the build tools'
  node_modules links.
- **It reaches no vendor and writes only for itself.** `.storybook/main.ts` sets `disableTelemetry`, and HOME and
  the caches are folders below the action's temporary folder.
- **The same sources give the same site** in both compilation modes. The driver deletes `project.json`, which holds
  the time of the run and which the site does not read. It also preloads `manager-entries.cjs`, beside it:
  Storybook imports each manager entry by its absolute path, which changes the names its minifier picks.
- **`//packages/tddy-storybook:every_story_is_in_it`** compares the story files with the built `index.json`, and names a
  missing one. A story lives in this package only (`scripts/story-placement.test.ts`).

`//packages/tddy-storybook:dev` is the Storybook **dev server** under Bazel:
`scripts/bazel-run.sh run //packages/tddy-storybook:dev [-- <storybook dev args>]` (default port 6006 on 127.0.0.1;
`-- -p 6007` for another). Its tools and npm packages are Bazel's — the `:code` and npm links the static Storybook takes,
in the `js_binary`'s runfiles, on the pinned Node — while the sources it serves are the workspace's own files, so an
edit hot-reloads; no `bun install` is needed. Its driver, `packages/tddy-storybook/dev/driver.mjs`, writes the Storybook
configuration that joins the two into `tmp/storybook-dev/` on every start:

- the stories are the workspace's `packages/tddy-storybook/src/**/*.stories.tsx`, and the preview re-exports the
  workspace's `.storybook/preview.tsx`;
- a web package import (`tddy-ui-web`, `tddy-client-web/testkit`) resolves through that package's `exports` to its
  source in the workspace;
- an npm import of a workspace source resolves from the same file's place in the runfiles, that is from its own
  package's `node_modules` there (CSS `@import`s through the package's `exports` with the `style` condition), and one
  that does not resolve there is an error, never the workspace's own `node_modules`;
- the sources of every web package in the runfiles, bun tests left out, are scanned for dependencies before the page
  loads, so a cold start does not re-optimise and reload mid-run.

It carries the tag `manual`, so no wildcard builds it. A web package the stories newly reach joins `_STORYBOOK_CODE` in
`packages/tddy-storybook/BUILD.bazel`, which the static Storybook and the dev server share.

`node_modules/<web package>` holds that package's `:declarations`, so an import resolves to its `.d.ts` files. A new web
package calls the macro and joins `MORE_WEB_PACKAGES` in `tools/web-dependencies/BUILD.bazel` (not the older list in
the root `BUILD.bazel`, whose change makes CI build every Rust target), which `//tools/web-dependencies:guard_test`
reads. Scripts that tests import from `scripts/` have targets in `scripts/BUILD.bazel`.

The npm packages come from `pnpm-lock.yaml`. It is derived from `bun.lock`, which decides the versions because
`bun install` is what developers run. After a change of `bun.lock`:

```bash
bun scripts/web-lockfile.ts write
```

The check `Generated code` fails when the two differ. No npm package runs an install script under Bazel. `write`
refuses one that has such a script until `scripts/web-install-scripts.json` says how it is covered.

`.bazelignore` lists the `node_modules` directories that `bun install` makes. A new web package adds its own.

## The crates proxy

`~/.cargo/config.toml` on this host replaces crates.io with the local caching proxy on
`127.0.0.1:3080`. Bazel does not see that file:

- **Resolution** — crate_universe runs cargo with an isolated, empty `CARGO_HOME`, so its splice
  (`cargo fetch`) reads the crates.io index and downloads **every crate in `Cargo.lock`** (about 1,400)
  directly from crates.io, not through the proxy. Turning the isolation off
  (`--repo_env=CARGO_BAZEL_ISOLATED=false`) does not help: cargo-bazel then fails with "Failed to get
  crate index config" on the replaced source. Every resolution pays for it — a checkout's first
  build, and one after a manifest or `Cargo.lock` change, because that `CARGO_HOME` is deleted afterwards — and
  Bazel prints next to nothing meanwhile: about 45 minutes at 100 KB/s. `.bazelrc` therefore sets `CARGO_BAZEL_TIMEOUT` to four
  hours for every host. rules_rust's own 600 s ends it with `cargo-bazel … splice … failed with exit code 256`,
  which is how Bazel reports a timeout.
- **Downloads** — each crate is an `http_archive` with a `https://static.crates.io/crates/<name>/<version>/download`
  URL, fetched by Bazel itself. A host with the proxy routes them through it with a downloader
  rewrite in the uncommitted `user.bazelrc`:

  ```
  # ~/.config/bazel/crates-proxy.cfg
  rewrite static\.crates\.io/crates/(.*) http://127.0.0.1:3080/api/v1/crates/$1
  block static.crates.io
  ```

  ```
  # <worktree>/user.bazelrc
  common --downloader_config=/Users/<you>/.config/bazel/crates-proxy.cfg
  ```

  The `block` line makes a download that escapes the rewrite fail instead of silently bypassing the
  proxy. The checksums come from `Cargo.lock`, so a proxied archive is verified like a direct one.
  With the shared repository cache, each archive is downloaded once per host either way.

Nothing machine-specific is committed: a host without the proxy builds straight from crates.io, and needs no
`user.bazelrc`.

## The npm registry of a host

The repository names the public npm registry, and CI uses it. A host that cannot reach it uses the private registry
of its `~/.npmrc` instead, after this one line:

```bash
scripts/bazel-host-registry.sh
```

It writes `~/.config/bazel/downloads.cfg`, which sends the public registry's addresses to the private one and blocks
the public one. When the private registry does not answer, the download fails; nothing falls back. It never copies a
token. Running it again changes nothing.

Every Bazel run on the host reads it. A plain `bazel` does so through a line in `~/.bazelrc`. The repository's scripts
skip that file, so `scripts/bazel-run.sh` and `tddy-code-restructuring` name `~/.config/bazel/tddy.bazelrc` themselves.

Bazel obeys one downloader file, the last one named. The script therefore takes over the lines of the files the host
already uses, such as the crates proxy's above. Run it again after changing one of those.

## Bazel's lockfile is not committed

`MODULE.bazel.lock` is git-ignored. With crate_universe it is ~5 MB, almost all of it generated crate
BUILD content derived from `Cargo.lock`. Committed, every dependency change on master would leave it
stale, and nothing would refresh it, so every Bazel run would rewrite it in the working tree. Kept
local, it caches the resolution per worktree; the versions it would pin are already fixed by
`MODULE.bazel` (Bazel modules) and `Cargo.lock` (crates). In CI the compile job of a run hands its lock file to the
jobs after it ([ci.md § Bazel check](ci.md#bazel-check)).

## CI

The **`Bazel`** checks (`.github/workflows/bazel.yml`) run on every push to `master`, on a manual dispatch, and on
every ready pull request; a `#forcebuild` comment starts them on a draft. They compile, lint and test the changed Rust
code and what depends on it, and their results are the required checks `Rust build`, `Rust tests` and `Rust lint`
([ci.md § What runs today](ci.md#what-runs-today), [§ Bazel check](ci.md#bazel-check)). They run on GitHub's
**Ubuntu 24.04 x86_64** runner (`ubuntu-24.04`, operator decision 2026-12-25). Its jobs install
**no C toolchain and no `-dev` packages**: clang, `libclang`, fontconfig and the PipeWire / SPA / GLib / Wayland / GBM / EGL / XCB sysroot come from
Bazel's hermetic Linux toolchain (#1369), so the check depends on #1369. No WebKitGTK or GTK package either: `tddy-desktop` builds
against [its own sysroot](#the-desktop-sysroot), which Bazel assembles. From apt the jobs that build add only
`pkg-config`; the zsh the Coder back-channel test of `tddy-agent-launch` starts comes from Bazel (`//bazel:zsh`). `libva-dev` is not installed: under #1369 `webrtc-sys` runs with no host `pkg-config`, so it
builds without VAAPI.

1. `bazel query //... --output=streamed_jsonproto` writes the main repository's rules with their inputs.
2. `scripts/bazel-affected.ts` takes the diff (a pull request's **cumulative** one, from the merge-base with
   `origin/master`, so a stacked PR builds the stack below it) and writes the lists of what to build, lint, run and
   link: the changed Rust code, what depends on it, or everything
   ([ci.md § What runs today](ci.md#what-runs-today) has the rules). `manual` targets are not run.
3. `scripts/bazel-changed.ts` builds, tests and lints those lists, the tests and the lint in shards
   (`scripts/bazel-changed-shards.ts`). `scripts/bazel-junit.ts` reads each test shard's `test.log`s into a JUnit
   report with a case per Rust test.

`scripts/bazel-coverage-check.ts` is a real coverage capture through Bazel, run by hand
([rust-code-analysis.md](../../ft/coder/rust-code-analysis.md#coverage-capture)). It shows that the
`coverage-harness` config in `.bazelrc` works: the config instruments the test targets of the package a capture
names, into an output tree of its own.

The scripts that run Bazel themselves do so through `scripts/bazel-run.sh`: the committed version, an empty
environment, no nix directory on `PATH`, no `~/.bazelrc`.

Each job that runs Bazel writes `common --config=ci` into `user.bazelrc`; the `ci` config in `.bazelrc` adds download retries,
plain progress output and a crate_universe splice timeout of 30 minutes (`CARGO_BAZEL_TIMEOUT`), shorter than the
four hours every other host gets (see [The crates proxy](#the-crates-proxy)), because a runner's link is fast.
It does not retry tests: a test that fails once fails the check.

**The cache**: on a `master` push one job fetches what every target needs (`build --nobuild //...`) and saves one
repository-cache entry (Bazel's downloads), trimmed to what it read and capped at 4 GB; every job of every run restores
the newest one, and a separate job deletes the older entries after each save. CI keeps no disk cache (`--config=ci` sets `--disk_cache=`): it is a second
copy of every output, and with it a build of every target fills the runner's disk. The jobs for the changed code keep
what they built in entries of their own ([ci.md § What a run keeps](ci.md#what-a-run-keeps)). Key, ceiling and retention: [ci.md § Caching and the 10 GB budget](ci.md#caching-and-the-10-gb-budget).
`--config=ci` sets `--repo_contents_cache=` so the entry holds downloads, not extracted repositories.

## The acceptance runner

```bash
scripts/bazel-acceptance.sh bazel/acceptance/bootstrap.txt   # one PR's list
scripts/bazel-acceptance.sh --all                            # every list: nothing regressed
```

A list holds `build <label>`, `test <label>`, `qemu-test <label>`,
`nonhermetic-test <tag> <label>` and `excluded <test file> <todo file>` lines. The runner checks
every `excluded` test is named by its TODO, then runs `bazel build` and `bazel test` under `env -i`
with a `PATH` holding no nix directory, refusing a `bazel` that resolves under `/nix`. Exit 0 only
when every list passes.

## Non-hermetic tests

Tests that require host capabilities Bazel's sandbox cannot provide are declared with
`nonhermetic_tests = […]` (whole `tests/<stem>.rs` files → `nonhermetic-test-<stem>`) or
`nonhermetic_unit_tests = […]` (exact in-crate test names skipped from `<name>-unit` and run with
`--exact` in `nonhermetic-<name>-unit`), tagged `external` (never cached), `no-sandbox`,
`nonhermetic`, and a capability tag: `nonhermetic_tag` (default `"qemu"`) for every file of a list.
`nonhermetic_tests` also takes a dict of file → capability, for a crate whose files need different
ones, and a list of capabilities for a file that needs a different one per platform:

```python
nonhermetic_tests = {
    "tests/tmux_reattach.rs": "host-tools",
    "tests/hermetic_build_action_acceptance.rs": ["cgroups", "seatbelt"],  # Linux jail, macOS jail
},
```

Such a target is listed once per capability (`nonhermetic-test <tag> <label>`), in the acceptance lists
and by `scripts/bazel-affected.ts`. Each capability has its own `.bazelrc` config:

- **`--config=livekit`** (`nonhermetic_tag = "livekit"`): the 36 suites that join a LiveKit server
  (`tddy-livekit-compat-tests`, `tddy-e2e-livekit`, the testkit's own, and the daemon, session-lifecycle and
  worktree-service ones). The server is `LIVEKIT_TESTKIT_WS_URL`'s to name;
  `scripts/bazel-livekit.sh [<label>…]` starts or reuses one, runs the set (`--config=livekit`, four
  tests at a time against the server) and stops what it started — a failed run included. Run by hand
  with the variable set, the tests use that server and leave it running:
  `LIVEKIT_TESTKIT_WS_URL=ws://127.0.0.1:7880 bazel test --config=livekit
  //packages/tddy-livekit-testkit:nonhermetic-test-livekit_testkit_integration …`. A run without a
  server fails the tests loudly; a `--config=livekit` target is tagged `external`, so Bazel never
  counts a cached pass for it.
- **`--config=qemu`** (`nonhermetic_tag = "qemu"`): tests that spawn `qemu-img` / `qemu-system-*`. On Linux
  they start the QEMU of `//bazel:qemu` (the pinned prebuilts of `rules_qemu`), which
  `scripts/bazel-qemu.sh` builds and the two runners (`scripts/bazel-vm-tests.sh`,
  `scripts/bazel-acceptance.sh`) put first on the tests' PATH; xorriso and ssh still come from the PATH
  behind it. On macOS the module has no binaries and the tests start the host's
  QEMU. Run them, and the qemu set as a whole, with `scripts/bazel-vm-tests.sh`
  ([ci.md § VM tests](ci.md#vm-tests-separate-workflow)).
  The targets whose tests are `#[ignore]`d boot guests (or build an image with Docker) and need a cloud
  image; without `--ignored` only the tests that drive `qemu-img` run, and no guest boots.
- **`--config=host-root`** (`nonhermetic_tag = "host-root"`): `tddy-supervisor` tests that verify
  real OS ancestor ownership all the way up to root-owned `/`. Bazel's `linux-sandbox` enters an
  unprivileged user namespace that maps only the caller's uid, leaving host uid 0 unmapped as
  `uid 65534` (`nobody`), which the supervisor must refuse. Needs neither nix nor root:
  `bazel test --config=host-root //packages/tddy-supervisor:nonhermetic-tddy-supervisor-unit …`.
- **`--config=cgroups`** (`nonhermetic_tag = "cgroups"`): Linux rootless jail tests
  (`tddy-sandbox-cgroups`, `tddy-daemon-sandbox`, `tddy-session-lifecycle`) that require a writable delegated cgroup v2 subtree (`Delegate=yes` or
  root) plus user/net/mount namespaces (`linux-sandbox` mounts `/sys/fs/cgroup` read-only):
  `bazel test --config=cgroups //packages/tddy-sandbox-cgroups:nonhermetic-test-jail_smoke …`.
  A test makes its scopes under its own cgroup, which it inherits from the Bazel **server**: run
  `bazel shutdown`, then Bazel inside a delegated unit (`systemd-run -p Delegate=yes …`, as
  `.github/workflows/bazel.yml` does). Where unprivileged user namespaces are refused (Ubuntu 24.04's
  `kernel.apparmor_restrict_unprivileged_userns=1`), the jail suites print `SKIP` and return, which libtest
  **reports as passed**. They fail instead when `TDDY_HOST_OFFERS` names `cgroups`, as the acceptance runner
  sets it for a capability you name (below). After a bare `bazel test`, pass
  `--test_env=TDDY_HOST_OFFERS=cgroups`, or read the `test.log` (with `--test_arg=--show-output`) before counting
  them as run.

- **`--config=seatbelt`** (`nonhermetic_tag = "seatbelt"`): macOS tests that apply a seatbelt profile of
  their own (`sandbox-exec`, or a jail that does). macOS refuses a second profile inside Bazel's
  darwin-sandbox (`sandbox_apply: Operation not permitted`, exit 71), so they run unsandboxed against the
  host's `/usr/bin/sandbox-exec`, which Bazel never fetches. They need nothing from nix:
  `bazel test --config=seatbelt //packages/tddy-sandbox-darwin:nonhermetic-test-seatbelt_confinement_acceptance …`.
  Screen a crate for them with `grep -ln 'sandbox-exec\|sandbox_apply\|seatbelt' packages/<crate>/tests`, then
  let the run decide: a test that also fails outside the sandbox (`--config=seatbelt`) is not a nesting
  case and stays `excluded` with its real cause in the TODO.
- **`--config=host-tools`** (`nonhermetic_tag = "host-tools"`): tests that run `tmux`, `ssh`, `ssh-keygen`
  or `ssh-agent` from the host, which Bazel does not deliver; the host's `PATH` is forwarded (`tmux`
  sits in `/opt/homebrew/bin` on macOS, off the sandbox's `PATH`):
  `bazel test --config=host-tools //packages/tddy-session-lifecycle:nonhermetic-test-tmux_tabs_acceptance …`.
  Find them by taking the tools off the test's `PATH` (`--test_env=PATH=<a copy of /usr/bin without them>`) over
  the whole list, not by grepping: a grep names files that never reach the tool and misses ones that do (lesson 74). The copy must
  keep the rest of `/usr/bin`: Bazel's own test runner resolves `bash` on that `PATH`, so `--test_env=PATH=/nonexistent`
  fails every target with `/usr/bin/env: 'bash': No such file or directory` before a test runs, proving nothing (lesson 76).
  The ripgrep behind `Grep` is not one of these tools: Bazel brings a pinned one (`//bazel:ripgrep`), and
  `TDDY_RG_BINARY` names it to the tests. Only the macOS half of `tddy-daemon-sandbox`'s
  `declared_tools_workspace_jail_acceptance` still runs the host's `rg`.

On CI the `host-tools`, `host-root` and `cgroups` tests run for the code a change reaches, in the job
`Test changed Rust code with host tools` ([ci.md § Tests with host tools](ci.md#tests-with-host-tools)), and the
`livekit` tests in the job `Test changed Rust code with LiveKit`
([ci.md § Tests with LiveKit](ci.md#tests-with-livekit)). No job runs the `qemu` and `seatbelt` sets.

A missing host tool fails the run loudly. In an acceptance list `qemu-test <label>` and `nonhermetic-test <tag> <label>` build the
target hermetically. The runner then **runs** the capabilities the caller names, each in a
`bazel test --config=<tag>` of its own after the hermetic run, and reports the rest as built and not run,
naming the command:

```bash
scripts/bazel-acceptance.sh --capabilities host-tools,host-root,cgroups,qemu bazel/acceptance/<node>.txt
```

**Naming a capability says the host offers it, so each of its tests has to run there.** The runner passes the name
to the tests as `TDDY_HOST_OFFERS`. A test asks `tddy_sandbox_fixtures::host_capability::host_offers`, which
panics where a named capability is missing and prints `SKIP:` elsewhere. A test that finds its
host unsuitable and returns says so on a line starting `SKIP:` or `Skipping:`, and libtest counts it as
passed. libtest may write the line after `test <name> ... `. The runner therefore runs a named capability with `--test_arg=--show-output` (libtest drops a passing
test's output otherwise), reads each target's `test.log` and fails on such a line, naming the target, the
test and the reason. A target that passed and wrote no log fails the run too: nothing then says it ran. A
test that skips itself has to announce it this way; one that returns without a word passes unseen. Tests in
no named set, the hermetic run and the `seatbelt` tests macOS runs unasked are not held to this.

A non-hermetic target is not tagged `manual`, so a wildcard runs it: `bazel test //packages/<crate>:all`
includes the crate's `nonhermetic-*` targets, `host-root` ones among them, without any `--config`. Pass
`--test_tag_filters=-nonhermetic` for the hermetic ones only. None of them runs as root: they run as the
caller, on temporary directories.

Before Bazel starts, `scripts/bazel-capabilities.sh require <tag>…` refuses a capability nobody defined and
names every host tool a named one is missing on the `PATH` the tests get (`host-tools`: `tmux`, `ssh`,
`sshd`, `ssh-keygen`, `ssh-agent`, `ssh-add`, and `rg` on macOS only; `qemu`: `xorriso`, `ssh-keygen` and `ssh`, plus the
host's `qemu-img` on macOS only — on Linux the runner builds the QEMU of `//bazel:qemu` itself;
`livekit`: `docker` and `curl`). `seatbelt`
needs no naming: on macOS the runner runs those itself (they need no nix).

## Conventions of `tddy_rust_crate`

For a package `name` (its Cargo name, dashes kept):

| Target | cargo equivalent |
|---|---|
| `name` | the library (`rust_library`, crate name with `_`); for a bin-only package, its binary |
| `bin-<bin>` | a `[[bin]]` of a package that also has a library |
| `example-<name>` | an example build, cargo's `--example` (the `examples` argument); `testonly`, since it takes the dev-dependencies |
| `<name>-unit` | the in-crate tests, cargo's `--lib` (excluding any `unit_test_skips` and `nonhermetic_unit_tests`) |
| `nonhermetic-<name>-unit` | `nonhermetic_unit_tests` run with `--exact` outside the sandbox (`--config=<nonhermetic_tag>`) |
| `test-<stem>` | one integration-test binary, cargo's `--test <stem>`; one per `tests/<stem>.rs`; `tests/<dir>/**` are shared support modules |
| `nonhermetic-test-<stem>` | a `nonhermetic_tests` file: no hermetic equivalent; run with `--config=<its capability>` |

Every target compiles with the version the workspace manifests declare as `CARGO_PKG_VERSION`
(`_VERSION` in `bazel/rust.bzl`; rules_rust's default is `0.0.0`).

`crate_features` lists the features cargo resolves for the package across the workspace (a
dev-dependency on itself with features turns those on). Tests run from the runfiles root with the
package's files as data, and `CARGO_MANIFEST_DIR` is set to the package's path relative to it, so a
run-time `env!("CARGO_MANIFEST_DIR")` names a directory that exists. A test that reads files of
another package (`CARGO_MANIFEST_DIR/../<other>/…`) lists them as `test_data` labels; the other package
needs a target for them, as a `filegroup` while it is not on Bazel itself
(`//packages/tddy-coding-agent-specs:specs`).

A JavaScript package that owns a fixture a Rust test reads has a **file-only `BUILD.bazel`**: it declares
`exports_files` of just those files, visible to the reading crate, and builds nothing (`tddy-web`,
`tddy-session-create-web`, `tddy-workqueue-web`). Data one integration test needs goes in
`per_test_data`. Add each exported file to `RUST_TEST_INPUTS` too, or a change to it is classified web-only
([ci.md](./ci.md#rust-inputs-inside-web-packages)). The runfiles hold only declared files, so a test that asserts a directory is **absent**
passes there whatever the checkout holds: give it the data that would contain it
(`tddy-tool-engine`'s `work_queue_vocabulary` takes `//:workspace-cargo-files` and `//:js-package-manifests`,
the latter for the JavaScript packages with no `BUILD.bazel`; a package with one is outside that
glob, so `scripts/bazel-excluded-tests.test.ts` asks the checkout itself that the forbidden names are absent). Two runs of one test may be alive at once, from
`--runs_per_test` or another worktree, so a fixture goes in a `tempfile::TempDir`, never a fixed `/tmp` path.

A package with a `build.rs` takes `build_script = True`: the script runs as a `cargo_build_script`
(`<name>-build-script`, build-dependencies from `[build-dependencies]`, the package's files as data, the
package directory as its working directory) and its `OUT_DIR` output feeds the library and every test.
`protoc = True` adds `PROTOC`, the prebuilt protoc of the registered toolchain (`toolchains_protoc`, pinned
in `MODULE.bazel`), so prost-build finds a protoc without nix or `PATH`.

A build script that links workspace crates takes `build_deps` (labels, next to its `[build-dependencies]` from
crates.io: `tddy-supervisor`'s uses `//packages/tddy-codegen`), and one split over `#[path]` modules or reading a
file with `include_str!` lists those files in `build_script_srcs` (`tddy-service`: `glob(["build/*.rs"])` and its
supplement file). A test that reads a config at the repository root takes it as `//:<file>`, which the root
`BUILD.bazel` exports.

When a test fails in Bazel and its binary passes when run by hand, bisect the environment on the test binary in its
`.runfiles/_main` (`env -i PATH=/usr/bin:/bin …`, adding variables one at a time) before suspecting the sandbox. Two causes
met so far: a host tool spawned by name (`cargo`, `tmux`, `qemu-img`) that a Bazel test's `PATH` lacks, and a GNU-only
flag in a script (`date +%s%3N`) that nix's coreutils hid. To try a `PATH` through Bazel give the value, `--test_env=PATH=<dirs>`
(the bare name copies the runner's own, bare, `PATH`). A crash with only `Aborted` in `test.log` needs `--test_arg=--nocapture`
and the macOS crash report. wasmtime on macOS: every engine in `tddy-zed-extensions` is built from `wasm_config::engine_config()` (#1337),
which turns the Mach-port exception thread off — a signal landing on that thread aborts the process.

## Which git runs

Every crate that spawns git builds its command from the resolved git program, never `Command::new("git")`;
`tddy-git-exec`'s guard test fails on any `packages/*/src` file that does. `tddy-git-exec` owns the resolution
(`resolved_git_program()`, and `git_command()` / `tokio_git_command()` with the crate's `tokio` feature, for the callers
that resolve and spawn in one place). A crate that may not depend on it
([flat dependencies](flat-dependencies.md)) takes a `GitProgram` (the contract part `tddy-git-exec-contract`) from its
caller and spawns with `GitProgram::command()` / `tokio_command()`. With `TDDY_GIT_BIN` unset the program is plain `git` on `PATH`, as before. Set, it must name an executable
file (a relative path resolves once against the directory the process started in, because Bazel passes
runfiles-relative paths and a test may change directory later), or the call fails with an error naming the variable:
there is no fall back to `git` on `PATH`. The variable is re-read on every call, so a test can set it for its own
duration. This is the one switch the stub-git nodes of `#bazel-rust-2` use to run tests against `tddy-git-stub`.
A crate that gains a git spawn gains `tddy-git-exec-contract` (or, where it resolves the program itself,
`tddy-git-exec`) in `Cargo.toml` and, when it is on Bazel, in `deps` (`dev_deps` for a test-only use). Where a site's function cannot return the error, a bad `TDDY_GIT_BIN` is reported the way that site
already reports a git that cannot be run.

## The stub git

Every test runs against `tddy-git-stub`, never the host's git (outside the fixed 7-test
`REAL_GIT_INTEROP_TESTS` set described below). The stub is our own Rust binary (`packages/tddy-git-stub`) that
implements the git CLI contract the workspace uses over a real `.git` layout with git's own object ids. It never spawns
a process (a guard test scans its source), and anything outside the contract exits 2 with
`tddy-git-stub: unsupported: git <argv>`: a refusal is loud, never a guess. Unknown `GIT_*` environment variables are
refused too; `GIT_EDITOR`, `GIT_SEQUENCE_EDITOR`, `GIT_PAGER`, and `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_<i>` /
`GIT_CONFIG_VALUE_<i>` are honoured.

- **Bazel**: `tddy_rust_crate(git_stub = True)` (the default) adds `//packages/tddy-git-stub:bin-tddy-git-stub` to every test
  target's `data` and sets `TDDY_GIT_BIN` to its runfiles path (running tests in parallel now that `host_git_until` is
  gone). Only `tddy-git-stub` itself sets `git_stub = False`, so its own tests drive the stub in-process through
  `tddy_git_stub::run`. Code that inspects the spawned git program's basename (such as `tddy-code-restructuring`'s
  spawn-record allow-list) recognises `bin-tddy-git-stub` alongside `tddy-git-stub` and `git`.
- **In a test**: build commands with `tddy_workspace_bins::git_stub::command()` (re-exported as
  `tddy_testing_commons::git_stub`). The helper lives in the dependency-free `tddy-workspace-bins` because a crate that
  `tddy-testing-commons` itself depends on cannot take it as a dev-dependency on Bazel (a dependency cycle).
- **Strict guard & real-git interop set**: the transitional `host_git_until` marker is deleted.
  `tddy-testing-commons`'s `host_git_marker_guard` fails if any `tests/` or `src/` file outside `tddy-git-exec` spawns
  `Command::new("git")` directly or carries a `host_git_until(` marker. Exactly **7** tests whose literal subject is
  real git wire/SSH/askpass/pack interop live in dedicated `tests/real_git_interop.rs` files and acquire
  `tddy_workspace_bins::git_stub::real_git_interop(<name>)`, verified against `REAL_GIT_INTEROP_TESTS` by the same
  guard.
- **A test that brings its own fake `git`** (a script on a child's `PATH`) starts with
  `let _fake_git = tddy_workspace_bins::git_stub::path_git_for_this_test();`, which unsets `TDDY_GIT_BIN` for that
  test so `PATH` lookup finds the fake. It is not a gap in the stub, so it carries no TODO.
- **Growing the contract**: add the command in `packages/tddy-git-stub/src/commands/`, add a scenario under
  `tests/scenarios/`, run `packages/tddy-git-stub/record-goldens.sh` (a person's tool, never a test; it records from
  real git) and commit the golden. Conformance tests compare the stub's stdout and exit code with the golden;
  error wording is pinned by hand in `tests/local_errors.rs`.

The full contract:
- **Local:** `init`, `config` (including `GIT_CONFIG_COUNT`/`KEY`/`VALUE`), `add`, `commit`, `status`, `log`, `show`,
  `rev-parse`, `branch`, `checkout` (including remote-tracking DWIM), `switch`, `symbolic-ref`, `for-each-ref`,
  `update-ref`, `show-ref`, `cat-file`, `ls-files`, `ls-tree`, `write-tree`, `commit-tree`, `reset`, `clean`, `mv`,
  `rm`, `worktree add|list|remove|prune`, and index lock enforcement.
- **Remotes:** `remote`, `fetch`, `push` (including `--force-with-lease`), `clone`, `ls-remote`, `url.insteadOf`,
  pushurls, and `remote.<name>.uploadpack`.
- **Diffs & history:** `diff` (all formats, renames, binary patches), `apply` (3-way, binary, renames, repo-less),
  `check-ignore`, `merge-base`, `rev-list`, `pack-refs`, `count-objects`, `update-index --index-info`, git's binary
  v2 index format, and `packed-refs` reads.
- **Merges:** `merge` (fast-forward, `--no-ff`, `--ff-only`, 3-way conflict markers, `--abort`/`--continue`/`--quit`),
  `merge-tree --write-tree`, `rebase` (`--onto`, stop on conflict, `--abort`/`--continue`/`--skip`), and `stash`
  (`push -u -m`, `list`, `apply`, `drop`, `pop`, `show`, `clear`).

## What is not on Bazel

The aim is that all of the repository's code ends up on Bazel. Every crate of the Rust workspace has a
`BUILD.bazel` as of `#bazel-rust-3` 10/12 (`#1348`), the last being `tddy-desktop`
(`packages/tddy-desktop/src-tauri`), and every test has a target: no BUILD file lists `excluded_tests`
and no acceptance list carries an `excluded` line. The per-crate records of what was once left out are
gone; the open host-capability gaps they found have their own entries in `docs/dev/todo/`.

**`tddy-desktop` builds on Bazel on macOS and Linux, in dev mode.** On Linux wry links `webkit2gtk-4.1`,
`libsoup-3.0` and `javascriptcoregtk-4.1`, which no other target needs: see [The desktop sysroot](#the-desktop-sysroot).
Two things make `tauri-build` work in a `cargo_build_script`: `build.rs` runs it in a writable
Cargo-shaped copy of the manifest under `OUT_DIR` when `OUT_DIR` has no `build` ancestor (`src/build_staging.rs`) and
copies its outputs back, and `tddy_rust_crate(build_script_link_crates = […])` hands it the `DEP_TAURI_DEV` and plugin
permission files that cargo gives a direct dependent of a `links` crate.

## The desktop application

The production binary is **`//packages/tddy-desktop/src-tauri:tddy-desktop-production`** (set
`desktop` of `bazel/binaries.tsv`): the same sources as the development targets, compiled against
the `custom-protocol` variants of Tauri — the feature that makes `generate_context!` embed
the dashboard bundle (`//packages/tddy-web:dist`, an input of the library compile at the path
tauri.conf.json's `frontendDist` resolves to) and makes `tauri::is_dev()`
false. Its `rustc_env` carries `TDDY_DESKTOP_MODE=production`, which compiles the
`tddy-desktop-mode=production` marker `scripts/bundle-desktop.sh` reads with `strings` to refuse
wrapping a development binary (one would bundle, install and show a blank window: it loads a Vite
server that is not there). Bazel builds the bundle with the app, so there is no binary with an empty
window. The app's two targets are `manual`, and the Rust checks leave out what needs the bundle; the release
run builds them.

The feature cannot be an annotation on the crate itself: crate_universe resolves features across
the whole workspace, so flipping it there would make every consumer of `tauri` embed the bundle.
Instead the annotations in `MODULE.bazel` define a second target **inside each generated Tauri
repository** — `tauri-macros` (whose compiled proc macro decides dev or production),
`tauri`, and the two plugins, which must link the production `tauri` or its types would not match
the builder's — and `packages/tddy-desktop/src-tauri/BUILD.bazel` swaps to them with
`bazel/tauri_production.bzl`'s `swap_to_production_tauri`. Every other crate keeps the resolved
target, so the development and production builds share one compilation of everything else. The
dependency lists in those annotations are copied from the rules crate_universe generates for the
versions `Cargo.lock` pins; a dependency bump that moves them fails the build loudly (a repository
or dependency is not found), and the four rules are re-copied from the generated BUILD files.

The e2e binary is **`:bin-tddy-desktop-wdio`** (set `desktop-e2e`, staged as
`target/debug/tddy-desktop-e2e` by `bun run e2e:build`): a development build of the same sources
with the crate's own `wdio` feature on, which compiles the WebDriver plugin into the app. The
plugin is `tddy-desktop`'s optional dependency behind that feature, and — because no workspace
member enables the feature, so the resolution would otherwise have no target for it — its
dev-dependency as well; only the wdio-featured targets link it.

`scripts/bundle-desktop.sh --binary <file> --bundles app|dmg|deb|appimage[,…] --out <dir>` wraps the
production binary in the installable bundles, at the paths `tauri build` used, and compiles nothing:
`./release --desktop` and the Snapshot desktop jobs call it. The `.deb` is `dpkg-deb` (it declares
the WebKit and GTK runtime libraries the binary links); the `.app` and `.dmg` are written directly
(`hdiutil` for the latter); the AppImage is `linuxdeploy` with its GTK plugin, downloaded on first
use from the releases tauri's own bundler fetches, each download checked against a pinned sha256,
and cached under the output directory.

## The desktop sysroot

The Debian Bullseye sysroot every Linux target builds against has no WebKitGTK 4.1 and cannot: Debian ships it from
bookworm, against a newer glibc and GLib. `tddy-desktop` alone is linked against a second sysroot, assembled from pinned
Ubuntu 22.04 packages. Its glibc is 2.35, the floor the desktop bundles have already, because CI builds them on
ubuntu-22.04. Every other binary keeps Bullseye and its glibc 2.31 floor.

- **Pins**: `bazel/linux-desktop-packages.json` names every package of both architectures by `snapshot.ubuntu.com`
  URL and SHA-256. A snapshot URL serves that file for good; a mirror path disappears at the next security update.
  There is no second source: with the files in neither Bazel's repository cache nor reachable on
  `snapshot.ubuntu.com`, a build of a desktop target fails, and no other target is touched. The files of one
  architecture are some 125 MB, which the CI cache holds once `master` has fetched them.
- **Regenerating**: `bun scripts/linux-desktop-packages.ts --snapshot <YYYYMMDDTHHMMSSZ>` takes the newer packages of
  that moment; without `--snapshot` it reproduces the committed list. It follows `Depends` from the `ROOTS` named in the
  script, and leaves out what puts nothing into a sysroot (`LEFT_OUT`). A crate that needs a further library adds its
  `-dev` package to `ROOTS`.
- **Assembly**: `bazel/linux_desktop_sysroot.bzl` downloads and unpacks them into
  `linux_desktop_sysroot_{amd64,arm64}` (~425 MB, fetched only for the architecture being built; host `python3` runs
  `bazel/linux_desktop_sysroot_prune.py`, which keeps the headers and libraries and makes every symlink relative).
- **Reaching it**: only the link of `tddy-desktop`'s binaries and tests takes it. `bazel/linux_desktop_link.bzl` adds a
  second `--sysroot` after the toolchain's own (clang takes the last one) and puts the files into the sandbox;
  `tddy_rust_crate(link_flags = …, link_files = …)` passes both on. Every crate is compiled as for any other program, so
  the app shares the compiled crates of the daemon it embeds. Code compiled against the older glibc links and runs with
  the newer one.
- **`pkg-config`**: the GTK and WebKit `-sys` build scripts run the sysroot's own `pkgconf`, over the sysroot's `.pc`
  files (`//bazel:desktop_pkg_config`, `PKG_CONFIG` in `MODULE.bazel`). The host's `pkg-config` and `.pc` files are
  never read, whether or not the host has GTK development packages. `x11-dl` gets no `pkg-config` at all: it `dlopen`s, and would compile the
  sandbox's `libdir` into the binary.
- **Tests** run on the host. None of the desktop tests loads a GTK or WebKit library (the linker drops what a test
  binary does not reference), so they run on a host with no such package. A test that opened a window would need
  WebKitGTK and a display on the host.
- **Running the built binary** takes the host's own WebKitGTK, as any local build does.
- **Cost**: with the release binaries built, 1,220 of the 1,526 compile steps of the production app are done
  (2026-12-28, x86_64). Left are the Tauri and GTK crates, the app and its link. As a target of a platform of its own,
  as it was before, it shared none.
- **Limit**: the `pkg-config` wrapper runs the sysroot's own `pkgconf`, a binary of the target architecture, so the
  desktop builds on a Linux host of that architecture and does not cross-compile.

**`webrtc-sys` (LiveKit's WebRTC FFI) links a prebuilt libwebrtc that its build script would download from GitHub; Bazel pins it instead.** `bazel/libwebrtc.bzl` declares the four host archives
(`webrtc-a545de4`, the tag that `webrtc-sys-build` 0.3.21 hard-codes; `scripts/libwebrtc-pin.test.ts` fails when `Cargo.lock` moves to another version) by SHA-256;
`//bazel:libwebrtc` selects the one for the host (`@platforms`) and exposes its directory as the make variable `WEBRTC_DIR`; the `webrtc-sys` annotation in `MODULE.bazel` hands it to the build script as
`LK_CUSTOM_WEBRTC` and to the crate's own compile as `compile_data` (rustc bundles `libwebrtc.a` into the rlib, so it must not also be a link input of whatever depends on it). Also in the annotation:
`CXXFLAGS=-std=c++20` (the toolchain's `-std=c++17` is placed before the build script's, and rules_rust appends this variable last), and a patch that drops two symlinks the `cxx` bridge leaves in `OUT_DIR`
(Bazel rejects a tree artifact holding a dangling link). Two more things are particular to this crate: `cxx`'s own `cxx_cc` library is overridden in the `crate.annotation` for `cxx`, because Bazel's include
check rejects its compile whenever the active Xcode SDK is not the Command Line Tools one; and a macOS link needs `-ObjC`, which `tddy-livekit`'s `build.rs` emits.
Without `LK_CUSTOM_WEBRTC` the script **downloads** the archive; the sandbox allows network by default, so that succeeds silently: `--sandbox_default_allow_network=false` turns it into a failure naming the URL.
**On Linux**, `bazel_cc_hermetic` supplies Clang (**24** on `linux-x86_64`, **LLVM 21.1.8** on `linux-aarch64`) and the pinned Debian Bullseye sysroots (`//bazel:linux_sysroot`), so **no host `clang-21`, PipeWire/SPA/GLib dev packages, or `pkg-config` are required** (`.bazelrc` sets `common:linux --repo_env=BAZEL_DO_NOT_DETECT_CPP_TOOLCHAIN=1`). In addition: (1) `MODULE.bazel` hands `webrtc-sys` `include/cxx.h` and `src/cxx.cc` from `cxx`'s annotation (`DEP_CXXBRIDGE1_HEADER` as a bare `$(execpath …)`, which rules_rust already makes absolute) because `crate_universe` replaces `cxx`'s build script with `cxx_cc`, and `cxx_cc`'s `srcs` are `[]` on Linux via `select()` so `webrtc-sys`'s `std::__Cr`-compiled `cxx.o` is the single runtime; (2) `bazel/webrtc-sys-linux-cxx-driver.patch` adds `--driver-mode=g++` to the Linux branch so the `.so.init.c` lazy-load shims compile as C++ when Bazel passes `clang` as `CXX` and drops the redundant host `pkg-config` loop (`add_gio_headers` supplies bundled glib headers), while `build_script_env` sets `PKG_CONFIG`, `CUDA_HOME`, and `LK_JETSON_MMAPI_DIR` to `/nonexistent`; (3) `bazel/webrtc-sys-out-dir.patch` sets `CARGO_TARGET_DIR` inside `OUT_DIR` before `cxx_build::bridges` so `cxx-build` does not try to write into `linux-sandbox`'s read-only `scratch` input directory (`os error 30`), then deletes that temp directory alongside the dangling symlinks. For `tddy-livekit-screen-capture` (`xcap`), `//bazel:linux_sysroot` + `//bazel:libclang` deliver `libpipewire-0.3` (`0.3.65`), `libspa-0.2`, `libxcb`, `libX11`, `libglib-2.0`, `libEGL`, `libgbm`, `libwayland-*`, and `libclang1-11` hermetically (with `bazel/libspa-sys-manifest-dir.patch`, `bazel/khronos-egl-no-pkg-config.patch`, `bazel/wayland-sys-no-pkg-config.patch`, and `bazel/khronos-api-relative-paths.patch`). `libz-sys` uses its bundled zlib (`LIBZ_SYS_STATIC=1`, `PKG_CONFIG=/nonexistent`).

`tddy_rust_api` accepts `proc_macro_crates = […]` for interface crates whose port traits use proc-macros such as `async-trait` (`//packages/tddy-screenshare/api`). `_NOT_PACKAGE_FILES` in `bazel/rust.bzl` excludes `"THIRD_PARTY_NOTICES"` so extensionless legal notice files are not placed into `compile_data` and misread as a second library target by `tools/flat-dependencies/guard.py`.

**A third-party build script that spawns a host tool needs the tool from Bazel, not from `PATH`.** `tree-sitter`'s `wasm` feature builds
`wasmtime-c-api-impl`, whose build script runs a bare `cmake -P cmake/install-headers.cmake` (it ignores `CMAKE`; script mode, so no make or ninja). The cmake
is `rules_foreign_cc`'s prebuilt one (`bazel_dep` and `tools.cmake(mode = "binary", version = …)` in `MODULE.bazel`); `//bazel:cmake` (`bazel/cmake.bzl`)
stages it and exposes its directory as the make variable `CMAKE_DIR`; a `crate.annotation` puts that directory on the script's `PATH`
(`build_script_env = {"PATH": "$${pwd}/$(CMAKE_DIR)"}`, `build_script_toolchains`). In an annotation a label of this repo is spelled `@@//bazel:cmake`.
Without the annotation the build fails with ``failed to spawn `cmake` ``. `bazel aquery` on the script's `CargoBuildScriptRun` shows the toolchain's directory as `PATH` and the cmake binary as an input.
A build script that writes into its own source tree (`tddy-workflow-recipes`'s regenerates the committed `generated/`) is not run by Bazel: the
generator is a function in `build/generate.rs`, `build.rs` calls it, and a test calls it into a temporary directory and compares with the committed files.

A test that only spawns a child process runs as it is: screen it (lesson 34) and stress it with
`--nocache_test_results --runs_per_test=60`. A stub script a test writes and runs under a deadline is written with
`tddy_sandbox_fixtures::executable_script::write_executable_script`, which execs it once, untimed, first (macOS's first exec
of a new file is slow, and slower under load; lesson 44). An in-crate test
that needs a host tool (`cargo`, `rustfmt`) is skipped by full name with `unit_test_skips`, the reason
beside the list in the BUILD file. A `[[bin]]` whose source is another package's is an `alias` to that package's target.
`unit_tests = False` drops a crate's `-unit` target when its in-crate tests import a crate that is not on
Bazel. Bazel resolves third-party features over the whole workspace (`serde_json/preserve_order` is on, as
a workspace-wide test run resolves it, not a single-package one), so a test that depends on a feature its crate does
not name can differ between the two.
A test that includes a source file with `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), …))` writes the path relative
to the test file instead (`include_str!("../src/x.rs")`): `CARGO_MANIFEST_DIR` is a runfiles-relative path under Bazel,
and `include_str!` resolves a relative path against the source file.
A test that reads the repository root (`CARGO_MANIFEST_DIR/../..`) gets the files it reads as `test_data`
(`//:e2e-root-files` for `tddy-e2e-scripts`), and makes that root absolute before it hands a child another working
directory. Bazel's test runner puts `.` first on `PATH` (`test-setup.sh`), so a test that runs a script from a directory
holding a file named like a command the script calls (`install`) passes the child
`tddy_e2e_scripts::path_without_relative_entries()` as `PATH`. Lesson 75.
A test that leaves a child running when it ends (a stand-in `sleep 300` registered with a daemon that keeps it) times out:
Bazel's test runner waits for every process the test started: stop the child when the test lets it go. A suite whose daemon looks for `tddy-tools` beside its own executable
names the staged test-bin directory in `TDDY_TOOLCHAIN_DIR` (`test_run_env`). Lesson 77.

A test that starts a workspace binary names it in `test_bins = {"<bin>": "<label>"}`: the label joins the tests' `data` and
`CARGO_BIN_EXE_<bin>` is set at compile time to its path relative to the runfiles root, where the tests run (`$(rootpath)`).
That path breaks the moment a test hands the child another working directory, so such a test wraps it in
`tddy_workspace_bins::absolute_program(env!("CARGO_BIN_EXE_<bin>"))`, which leaves cargo's absolute path alone. A label named
like its binary (a bin-only package, `//packages/tddy-acp-stub`) also sets `TDDY_WORKSPACE_BIN_DIR` to its package, which is
where `workspace_bin("<bin>")` looks. Binaries of several packages, or a target not named like its binary
(`tddy-tools` is `//packages/tddy-tools-cli:tddy-tools-cli`), set `stage_test_bins = True`: `bazel/bin_dir.bzl`'s
`workspace_bin_dir` rule stages `<name>` symlinks to all of them in one `<crate>-test-bin-dir` directory that
`TDDY_WORKSPACE_BIN_DIR` names (the macro does it without the flag once two bin-only packages are named). Lessons 46, 72.
A test that reads `CARGO_BIN_EXE_<bin>` at **run** time (`std::env::var_os`, to link it into a stub `PATH`
directory) takes `tddy_workspace_bins::bin_exe("<bin>")`, which makes it absolute (else `workspace_bin`): a link to the
runfiles-relative value dangles. Production code that finds its toolchain beside its own executable (the daemon's
`TddyToolchain`, cargo's `target/debug`) is pointed at the staged directory with
`test_run_env = {"TDDY_TOOLCHAIN_DIR": "<package>/<crate>-test-bin-dir"}` (`tddy-session-lifecycle`, lesson 74).

**The e2e rigs** (packages/tddy-e2e/{coder,livekit,screen}) are the test programs with the tag `e2e`. Most start the shipped
`tddy-coder` from outside and link none of its code, so `scripts/bazel-e2e.sh build` builds them apart from it, with `-c opt`
(the check `E2E rig build`). A rig that starts the program is built without its runfiles, because they hold the program, which
`Release build` builds. The other rigs are built whole. Their runfiles also bring what Bazel runs every test with, such as
`//bazel/test_runner`, so running the rigs later compiles nothing. `scripts/bazel-e2e.sh test [--prebuilt]` runs the tests: the
hermetic ones with one `bazel test`, the ones that need a LiveKit server through `scripts/bazel-livekit.sh`. With `--prebuilt` it
first builds everything whole out of the cache and refuses to run when Bazel had to do work itself, so the check `E2E tests` can
never build.

A test that runs `cargo` (`tddy-testing-commons`' `dependency_graph`) gets the toolchain's own: its label
(`@rules_rust//rust/toolchain:current_cargo_files`) goes in `test_data` and `test_run_env = {"CARGO": "../$(rlocationpath <label>)"}`
names it. `test_run_env` is the tests' run-time environment, unlike `rustc_env`. A test that runs cargo over the real
workspace, or reads sibling crates, takes their cargo files as `test_data` (next paragraph).

A test whose code runs `cargo` or `rustfmt` **by name** (the restructure engine's compile gate and tidy —
`tddy-code-restructuring`'s unit and integration suites and `tddy-index-daemon`'s plan-apply tests) sets
`test_toolchain = True`: the toolchain's `cargo` (and its `clippy` wrapper), `rustc`, `rustdoc`, std and `rustfmt` join the test data, and the test calls
`tddy_workspace_bins::toolchain::toolchain_on_path()` once before it starts the code, which makes their directories
absolute, puts them first on `PATH` and gives cargo a `CARGO_HOME` under `TEST_TMPDIR`. Never the host's cargo.
Lesson 57 and Lesson 60.

A test that drives a **live rust-analyzer** (the restructure engine's acceptance suites) also sets
`test_rust_analyzer = True`. `bazel/rust_analyzer.bzl` pins three things by SHA-256, all of the Rust release
`MODULE.bazel` names (`scripts/rust-analyzer-pin.test.ts` fails when the two versions drift): the `rust-analyzer`
component for the four host platforms, `rust-src`, and the crates the standard library depends on. None of the three
comes from the host, and no test needs the network:

- **rust-analyzer** is staged beside the libraries of the toolchain's rustc (`//bazel:rust-analyzer`): the component is
  built to be installed into that sysroot and loads `librustc_driver` through `$ORIGIN/../lib`. The proc-macro server is
  the sysroot's own `libexec/rust-analyzer-proc-macro-srv`, so it cannot differ from rustc.
- **rust-src** is not in the toolchain's sysroot; `toolchain_on_path()` sets `RUST_SRC_PATH`.
- **std's dependencies**: rust-analyzer runs `cargo metadata` over the standard library's workspace, which makes cargo
  download them from crates.io. The repository rule fetches them instead, by the checksums of the library's own
  `Cargo.lock`, and the test's cargo home replaces crates.io with that directory and sets `net.offline`.

Raising the toolchain version means raising `RUST_ANALYZER_VERSION` and recomputing the five checksums in that file.

**What a live suite reserves.** A rust-analyzer suite runs one test at a time and is tagged `cpu:2` and
`resources:memory:3000` (`per_test_attrs` in the crate's `BUILD.bazel`), so a machine of four CPUs runs two at a time.
The list there records the longest each suite was seen to take on four CPUs, and a suite's timeout is at least four times
that (`moderate`, else `long`). A new live suite joins the list with its own measurement.

**Cargo files of sibling crates.** `tddy_rust_crate` declares `<name>-cargo-files` for every crate (its `Cargo.toml`,
`build.rs` and the `src`, `tests`, `benches` and `examples` trees). The root `BUILD.bazel` lists the workspace members twice:
`_ON_BAZEL` (crates with a `BUILD.bazel`, each contributing its own filegroup) and `_OFF_BAZEL` (a root glob over the crates
that have none yet), and `//:workspace-cargo-files` is both plus the root `Cargo.toml` and `Cargo.lock`. A test that
reads a few named siblings (`tddy-core`'s shape tests) lists their `-cargo-files`; one that scans or runs cargo over every
crate (`tddy-remote-shell`'s `one_ssh_spawn_site`, `tddy-daemon-extensions`' satellite tests) takes
`//:workspace-cargo-files`. **A crate that gains a `BUILD.bazel` moves from `_OFF_BAZEL` to `_ON_BAZEL` in the same PR.**

The test-support crates: `tddy-testing-commons` (builders, fakes, stub servers and scripts, the workspace graph) is on
Bazel. Its two sandbox modules live in their own crates so that crates needing only a probe script do not inherit the
runner's graph: `tddy-sandbox-fixtures` (on Bazel) and `tddy-sandbox-testkit` (needs `tddy-sandbox-runner` and
`tddy-sandbox-darwin`, so it comes with the protobuf-codegen cause).

A passing source-scanning guard (`fs_port.rs`) is worth one negative control when its crate moves:
plant a direct `std::fs::read("x")` in the crate's `src/lib.rs`, run its guard target, expect a
failure that names the line, then restore the file (see the skill, lesson 13).
