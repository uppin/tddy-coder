# AGENTS.md

**Project:** TDD-focused development workflow. Uses plan-tdd-one-shot command for feature development from planning through production readiness.

## Project Structure

| Package | Type | Description |
|---------|------|--------------|
| `packages/tddy-core` | Library | CodingBackend trait, Workflow state machine, output parser, Claude/Mock backends |
| `packages/tddy-coder` | Binary | CLI: `--goal plan`, reads stdin, produces PRD.md + TODO.md |
| `packages/tddy-web` | Web app | React dashboard for dev progress tracking (Storybook, Cypress) |

## Toolchain

**Rust workspace**: Root `Cargo.toml` defines the workspace members and `Cargo.lock` is what Bazel resolves the crates from. Bazel builds and tests them; [docs/dev/guides/bazel.md](docs/dev/guides/bazel.md) is the reference.

**Bun workspace**: Root `package.json` with `workspaces: ["packages/tddy-web"]`. Run `bun install` from repo root. See [Bun Workspace](#bun-workspace) for build and test commands.

**Cargo is never run or touched here.** No cargo subcommand (`build`, `check`, `test`, `clippy`, `fmt`, `run`, `update`, `metadata` or any other) is run — by agents or by dev scripts — and never hand-edit `Cargo.toml` or `Cargo.lock` to fix a build. All Rust build, check, lint and test goes through Bazel: `scripts/bazel-run.sh build //packages/<pkg>:all` to build, `scripts/bazel-run.sh build --nobuild //packages/<pkg>:all` for a compile/analysis check, `scripts/bazel-lint.sh //packages/<pkg>:all` to lint, and `./test -p <pkg>` (scoped) to test. Root and per-crate `Cargo.toml` and `Cargo.lock` stay in the tree only as inputs Bazel's crate_universe reads to resolve crates (`MODULE.bazel`: `crate.from_cargo`); they aren't a build system here. When a dependency declaration in a `Cargo.toml` changes, update `Cargo.lock` in the same commit through Bazel only — `scripts/bazel-run.sh run --run_under=/usr/bin/env //:crates_repin`, crate_universe's repin, which is the one sanctioned way the lock is ever rewritten here — never by running cargo directly or hand-writing lock stanzas; `bun scripts/cargo-lock.ts` only checks the result.

**Nix** provides the development environment (rustc, rustfmt, clippy, rust-analyzer, bun, node). Bazel brings its own Rust toolchain and needs no nix shell; the shell's toolchain serves rust-analyzer only.

**CI builds, tests and lints only the changed crates since 2026-12-27**, not the crates that depend on them, and runs
no end-to-end or web test ([ci.md § What runs today](docs/dev/guides/ci.md#what-runs-today)). So check locally what
your change reaches beyond its crate.

**Bazel builds the Rust of this repository, on hosts and in CI.** The required `Rust build`, `Rust tests` and
`Rust lint` checks (`.github/workflows/bazel.yml`, Ubuntu 24.04) compile, lint and test the changed Rust code and what
depends on it on every ready pull request and on `master`; a `#forcebuild` comment starts them on a draft. `scripts/bazel-acceptance.sh --all`
checks every crate locally. See [docs/dev/guides/bazel.md](docs/dev/guides/bazel.md); a crate's `BUILD.bazel`
and the numbered lessons of writing one are in the
[`migration-to-bazel`](.agents/skills/migration-to-bazel/SKILL.md) skill.

### Verification: scope it locally, run it in full on CI

**Never run a full-repo build or test locally.** A bare `./test`, a Bazel build or lint of the whole
workspace, or a full Cypress run costs tens of minutes to hours on a dev machine,
competes with other worktrees for the shared Bazel caches, and reports **pre-existing failures from packages you
did not touch** — noise that is routinely misread as damage from the current change.

**Locally: scope every gate to the packages you actually touched, and say that you scoped it.**

| Gate | Local (scoped) | Never locally |
|------|----------------|---------------|
| Test | `./test -p <pkg>` (repeat `-p` per package), `./test -- <test_name>` | bare `./test` |
| Build | `scripts/bazel-run.sh build //packages/<pkg>:all` — [bazel.md](docs/dev/guides/bazel.md) has what one package builds | a Bazel build over every package |
| Lint | `scripts/bazel-lint.sh //packages/<pkg>:all` | a Bazel lint over every package |
| Format | `scripts/bazel-lint.sh --fix-format //packages/<pkg>:all` | a format rewrite over every package |
| Web | the targets of the package you touched: `scripts/bazel-run.sh test //packages/<pkg>:unit`, and the one `:component-<n>` group that holds the spec under change | every `:component-<n>` group, or a full `cypress:e2e` (~50 min, 207 specs) |

**For full-repo verification, push and read the PR checks — do not reproduce CI locally.** CI is the
authority on whole-workspace health, and it runs in parallel on clean machines:

```bash
git push origin "$(git branch --show-current)"
scripts/ci-status.sh --watch        # block until the run finishes
scripts/ci-status.sh --failures     # failing test names, files, assertion messages, log tails
```

**A draft PR is not built.** CI skips drafts until they are marked ready for review or carry a `#forcebuild` comment (`gh pr comment <N> --body '#forcebuild'`), and a skipped check is **not** green. A PR is readied only by wrapping its docs **first**, then marking it ready — that sequence belongs to `/pr-wrap` (and `/pr` always leaves the PR ready for review — running `/pr-wrap` first when the branch carries its own `1-WIP/` docs, halting rather than readying an unwrapped changeset; `/draft-pr` is the one that leaves a draft). To get CI on a draft, comment `#forcebuild`. See [docs/dev/guides/ci.md § Draft PRs](docs/dev/guides/ci.md#draft-prs).

**Bazel runs on every ready pull request and on `master`** (operator decision, 2026-12-26: Bazel is the only
thing that builds the Rust). On a draft, `#forcebuild` starts it with the other checks, and later pushes to that
draft are built too. See [docs/dev/guides/ci.md § Bazel check](docs/dev/guides/ci.md#bazel-check).

`scripts/ci-status.sh` reports per-check state plus **pass/fail test counts** for the current
branch's PR; a bare number targets that PR (`scripts/ci-status.sh <PR>`). See
[docs/dev/guides/ci.md](docs/dev/guides/ci.md) for what each check covers and what the gate
deliberately skips.

**When claiming a change is green**: quote the scoped local run for the packages you touched, and
the CI result for everything else. Never claim whole-workspace green from a local run, and never
report a full-repo run you did not actually complete.

**Watch GitHub sparingly.** Every agent shares the operator's 5,000 REST requests/hour. To wait
for CI, run `scripts/ci-status.sh --watch` in the background under `timeout`, never `gh run watch`
(it polls every 3 s). Keep one watcher per PR. A foreground command that times out keeps running,
so do not start another one.

### Freeing disk

Free disk with **`scripts/bazel-cache-gc.sh`** (`release <worktree>` after a `git worktree
remove`, `gc` for the shared caches) and with **`bazel clean`** in the worktree you are done with (`--expunge`
removes its output base). Never delete another worktree's output base or a shared cache by hand; see
[docs/dev/guides/bazel.md § Caches shared by every worktree](docs/dev/guides/bazel.md#keeping-them-from-filling-the-disk).

### Setup (one-time)

```bash
nix flake lock   # Generate flake.lock
nix develop      # Enter dev shell
```

With **direnv**: `direnv allow` once; the shell loads automatically when you `cd` into the project.

### Root scripts

| Script | Purpose |
|--------|---------|
| `./dev` | Enter nix dev shell with profile (persists across `nix gc`). With args: run command inside shell, e.g. `./dev bun run build` or `./dev echo "Hello"`. |
| `./release` | Build optimized production binaries (`tddy-coder`, `tddy-tools`, `tddy-daemon`, `tddy-supervisor`, `tddy-askpass`, `tddy-remote-git-repo`, `tddy-session-sync`, `tddy-sandbox-runner`, `tddy-index-daemon`, `tddy-ios-emulator`) and the `tddy-web` bundle. Output: `target/release/...` and `packages/tddy-web/dist`. **`./release --headless`** builds only the binaries, no bundle (what `./install --systemd --build --headless` and `./snapshot-mode build-local` run). **`./release --desktop`** additionally builds what `./install --desktop` ships. **`./release` is ONE Bazel build whatever its options**: they only decide which targets go into it — the `release` set of `bazel/binaries.tsv`, `//packages/tddy-web:dist` unless `--headless`, and the application with `--desktop` — and the output paths come from that same invocation (`bazel build --show_result`, no cquery afterwards; `scripts/bazel-bins.sh --web-dist`). Bazel orders the application after the bundle it embeds (the bundle is in the application target's `compile_data`), so the script keeps no order; `--headless` with `--desktop` is still an error, because the application needs the bundle. It bundles **only the artifact that gets installed** — the `.app` on macOS, nothing on Linux (`./install --desktop` copies the binary) — because `tauri.conf.json` lists `dmg`/`deb`/`appimage` too and nothing in `./install --desktop` copies them; on macOS the `dmg` is produced after the `.app` and `hdiutil` can fail even though the `.app` itself is already complete, so bundling it by default made `./install --desktop --build` report a failure for an artifact nobody wanted. **`./release --desktop --installers`** opts those targets back in; a `dmg` failure there still names the `.app` so `./install --desktop` can install it. `--installers` without `--desktop` is an error, as is any unrecognised argument. |
| `./install` | Install **`tddy-supervisor`**, **`tddy-daemon`**, **`tddy-coder`**, **`tddy-tools`**, **`tddy-remote-git-repo`** (git's `GIT_SSH_COMMAND` shim), **`tddy-askpass`** (ssh's `SSH_ASKPASS` helper for a daemon-run clone, resolved as a sibling of the daemon), **`tddy-session-sync`** (mirrors a session's worktree) **`tddy-sandbox-runner`** (runs *inside* every jail the daemon spawns, so it must land beside `tddy-daemon` — the daemon resolves it as a sibling of its own executable) **`tddy-index-daemon`** (the warm rust-analyzer index, spawned by the daemon and resolved the same sibling way) and **`tddy-ios-emulator`** (the iOS Simulator screen-sharing bridge, which also lists the booted simulators; resolved the same sibling way, lists nothing off macOS) — the first two are clients, shipped so they are on `PATH`: `sudo ./install --systemd` downloads the GitHub release (`snapshot`) binaries by default, verified against its `SHA256SUMS`; `--from-build` installs this checkout's `target/release` instead, and optional `--build` runs `./release` first (or `./release --headless` with `--headless`), implying `--from-build`. **System mode** installs one unit, **`tddy-supervisor.service`** (root), which starts `tddy-daemon` as an unprivileged child declared in `supervisor.yaml` — so no `tddy-daemon.service` is written, and an inherited one is masked. **`--user`** installs a per-user `tddy-daemon.service` via `systemctl --user` and **no supervisor**: rootless, it could neither setuid nor delegate cgroups, so it would broker nothing. `--headless` installs without requiring/shipping **`packages/tddy-web/dist`** (daemon serves `/rpc` + `/api/config`, no UI). Path overrides: `INSTALL_PREFIX`, `INSTALL_BIN_DIR`, `INSTALL_CONFIG_DIR`, `INSTALL_SYSTEMD_DIR`, `INSTALL_WEB_BUNDLE_DIR`, `INSTALL_DAEMON_LOG_DIR`, `INSTALL_AUTH_STORAGE_DIR`, `INSTALL_SUPERVISOR_SOCKET_PATH`, `INSTALL_DAEMON_SOCKET_PATH`; test harness: `INSTALL_NO_SYSTEMCTL=1` skips the root check and `systemctl` (it does not redirect paths — override the four dirs too). |
| `./install --desktop` | Install **Tddy Desktop** locally — a *different deployment* from `--systemd`, and the two are an error in one run. The application's own process **is** a `tddy-daemon`, so this installs **no unit, no service user, no web bundle directory, no served port** and neither `tddy-daemon` nor `tddy-supervisor`. (`desktop.yaml` still declares `listen.web_port` — `runtime::build` requires it, and here it names the loopback port a GitHub sign-in returns on, not a listener.) The rendered config leaves `github:`, `livekit:` and `users:` unset, so the installed app opens on its settings and has **no sessions** until an identity is configured — see `docs/dev/todo/2026-09-18-desktop-install-configures-no-identity.md`. macOS: `Tddy Desktop.app` into `~/Applications`, plus a `tddy-desktop` launcher on `PATH` that `exec`s the binary *inside* the bundle (a symlink would break bundle identity and the daemon's sibling-binary lookup). Linux: the binary into `$BIN_DIR`, a `.desktop` entry and a hicolor icon under `$XDG_DATA_HOME`. Both: `tddy-coder`, `tddy-tools`, `tddy-sandbox-runner`, `tddy-index-daemon`, `tddy-ios-emulator`, `tddy-remote-git-repo`, `tddy-askpass`, `tddy-session-sync` on `PATH` (on macOS also inside `Contents/MacOS`, which is how the sibling lookup resolves them). Config is rendered from `desktop.yaml.production` to **`~/.tddy/desktop.yaml`** — **the only file a release build reads** (no `TDDY_DAEMON_CONFIG`, no `dev.desktop.yaml`, no upward walk; see `packages/tddy-desktop/src-tauri/src/config_source.rs`) — and an existing one is never overwritten. By default the CLI binaries download from the GitHub release and, on Linux, the application binary comes out of its desktop `.deb` (macOS has no downloaded build and names `--from-build`); `--from-build` installs this checkout's build, and `--build` runs **`./release --desktop`** first, which builds the binaries, the bundle the app *embeds* and the app in one Bazel build. Path overrides: `INSTALL_TDDY_HOME`, `INSTALL_BIN_DIR`, `INSTALL_DESKTOP_APP_DIR`, `INSTALL_XDG_DATA_DIR`, `INSTALL_DAEMON_LOG_DIR`, `INSTALL_AUTH_STORAGE_DIR`. |
| `./publish.sh` | Package the release binaries + web bundle as a `.deb` and upload it to an apt repo: `./publish.sh <repo-path> [--build]` (`<repo-path>` is rsync-style, local or `host:dir`). Installs to `/usr/bin` (`tddy-daemon`, `tddy-coder`, `tddy-tools`, `tddy-remote-git-repo`, `tddy-askpass`, `tddy-session-sync`, `tddy-sandbox-runner`, `codex-acp`), `/usr/share/tddy/web`, `/etc/tddy/daemon.yaml` (conffile), `/lib/systemd/system`. Overrides: `PUBLISH_PKG_NAME`, `PUBLISH_VERSION`, `PUBLISH_ARCH`, `PUBLISH_MAINTAINER`, `PUBLISH_DEPENDS`, `PUBLISH_INCOMING`, `PUBLISH_GPG_KEY_ID`. Refresh repo metadata afterwards (e.g. `reprepro processincoming default`). **Does not yet ship `tddy-supervisor` or its unit** — see `docs/dev/todo/`. |
| `./test` | Run Rust tests with Bazel (`scripts/bazel-test.sh`; needs bazel or bazelisk, neither nix nor cargo). Every target runs even after one fails, so a scoped run reports the whole package. Writes output to `.verify-result.txt` (agent workaround for Cursor terminal capture). Usage: `./test -p tddy-core` — one package; `./test -- test_name` — a specific test; `./test` — **everything, which is a CI job, not a local one** (see [Verification](#verification-scope-it-locally-run-it-in-full-on-ci)). Refused whole in snapshot-only mode — the web test path there is `./dev bun test …`. |
| `./snapshot-mode` | Switch **this worktree** to CI snapshot binaries only (`on|off|status|build-local`): `on` stages the newest green-master snapshot, `SHA256SUMS`-verified, into `~/.cache/tddy/snapshots/<sha>/` and records the SHA in the gitignored `.tddy/snapshot-mode`; the launchers then resolve binaries from `TDDY_WORKSPACE_BIN_DIR` and every Rust build refuses with the approved error. macOS and a stack base whose Rust changes no snapshot has make `on` exit 2 asking for `build-local` — an explicit decision (the agent's or its orchestrator's, recorded in the PR's `## Decisions`), never automatic; a snapshot newer than the base warns, proto/gen drift fails; no fallback of any kind. See [docs/dev/guides/ci.md § Snapshot-only worktree mode](docs/dev/guides/ci.md#snapshot-only-worktree-mode). |
| `./clean` | `rm -rf target/debug` — drops the binaries Bazel staged there (what `./web-dev`, `./desktop-dev` and the launchers run); they are staged again on the next start. The Bazel caches are `scripts/bazel-cache-gc.sh`'s, and `bazel clean` empties the build tree (see [bazel.md](docs/dev/guides/bazel.md)). |
| `./verify` | Same run as `./test` with no argument: every hermetic Rust test, with Bazel, output written to `.verify-result.txt`. Use when agent terminal capture fails; read that file for verification evidence. Unscoped, so it is a CI-sized job — prefer `./test -p <pkg>`. |
| `scripts/bazel-cache-gc.sh` | Delete the Bazel caches nobody needs: `release <worktree>` (the output base of a worktree that was removed or cleared — run it after a plain `git worktree remove`), `sweep` (orphaned output bases), `trim` (disk-cache entries unused for 2 days; over the 20 GB size limit also the least recently used ones), `gc` (both), `watch` (`gc` every five minutes). A running build and an existing worktree's output base are never swept. See [docs/dev/guides/bazel.md](docs/dev/guides/bazel.md#keeping-them-from-filling-the-disk). |
| `scripts/ci-status.sh` | Report GitHub Actions status for the current branch's PR: per-check state plus **pass/fail test counts**. `--failures` adds failing test names, files, assertion messages and failing-step log tails; `--watch` blocks until the run finishes; a bare number targets that PR. See [docs/dev/guides/ci.md](docs/dev/guides/ci.md). |
| `scripts/run-ci-script-checks.sh` | Run the two halves of the CI `Generated code` job that need no build — the script tests of the `CI script tests` step and `scripts/generated-code.sh check` — on a host without nix, with the tools installed from the private npm registry into a cache under `~/.cache/tddy/ci-script-tools/`. `scripts/run-ci-script-checks.sh [script-tests|generated-code]`; both halves when no half is named. See [docs/dev/guides/ci.md](docs/dev/guides/ci.md). |
| `./web-dev` | Start **`tddy-daemon`** (see **`DAEMON_CONFIG`** / **`dev.daemon.yaml`**) and the **`tddy-web`** Vite dev server with **`/rpc`** proxy. **LiveKit** comes from a Docker container `web-dev` starts on ephemeral ports and removes on exit (`scripts/dev-livekit.sh`), unless `.env` sets all of `LIVEKIT_URL`/`LIVEKIT_API_KEY`/`LIVEKIT_API_SECRET`, in which case that server is reused (it must answer; a partial set is an error). The daemon and Vite ports are **ephemeral** unless pinned (`DAEMON_PORT`, `VITE_PORT`, a port in `VITE_URL`); a held pinned port is an error naming its holder — `web-dev` never kills what it did not start. Everything a run starts is stopped on any exit, and recorded in `tmp/web-dev.run` so the next run stops what a `kill -9`ed one left behind (`scripts/dev-process.sh`). **`--headless`** runs the backend alone. **`--build`** builds every binary the running stack can *invoke* — the `dev` set of **`bazel/binaries.tsv`**, through `scripts/bazel-bins.sh`, the same set `./install` ships beside the daemon — because each is resolved as a sibling of the daemon binary and then as a bare name on `PATH` with **no existence check**, so a missing one is not a build error but a session that will not start. **`--resolve-private-repo`** installs the JS dependencies through the local private npm registry (`bun run local-registry-install`, `LOCAL_REGISTRY_URL`) instead of the public one. Both flags are consumed here; every other argument passes through to `tddy-daemon`. See [docs/ft/web/local-web-dev.md](docs/ft/web/local-web-dev.md). |
| `./desktop-dev` | Start **Tddy Desktop** in development: the Bazel-built development binary (the app's own process hosts a `tddy-daemon`) plus the **`tddy-web`** Vite dev server, against the checkout's **`dev.desktop.yaml`** and **`tmp/.tddy`** so a dev run never touches an installed app's `~/.tddy`. Takes the same **`--build`** and **`--resolve-private-repo`** as `./web-dev` — the default build stages the `dev` set of `bazel/binaries.tsv` **and** the app binary with Bazel, since the hosted daemon resolves the siblings and nothing else builds them. Every other argument passes through to the application binary. A worktree in snapshot mode refuses to start: the development app is a Bazel build, and a snapshot carries the release binaries only. |
| `./vm-tests` | Run the **VM-backed production tests** — the ones that boot a real QEMU guest. Deliberately **not** part of `./test`: every one is `#[ignore]`d, so a default run reports them as ignored and boots nothing. `./vm-tests` — all suites; `./vm-tests <substring>` — matching tests only; `./vm-tests --list` — show the suites. Requires **`TDDY_CLOUDINIT_BASE_IMAGE`** (exported or in `.env`); nothing is downloaded. Warm the cache with `./run-vm-testkit` first so the bakes are a one-time cost. Each suite runs `--test-threads=1` — not optional, since these bind fixed host ports and QEMU derives its monitor socket path from the port alone. |
| `./run-index-daemon` | Start or reuse this checkout's **`tddy-index-daemon`** — the warm rust-analyzer index `tddy-tools restructure` runs against when **`TDDY_INDEX_SOCKET`** is set, instead of paying a cold crate-graph load (six to ten minutes on this workspace) per invocation. Narration on stderr, one line on stdout: `export TDDY_INDEX_SOCKET=<path>`, so `eval $(./run-index-daemon | grep '^export ')` works. It does **not** warm by default — the index loads on first use, and the daemon lets a language server go after 10 minutes unused; **`--warm`** loads this checkout's crate graph before returning, and `--no-warm` is still accepted. `--status` **dials** the socket (`tddy-index-daemon --ping`) rather than trusting a pid, and exits non-zero when nothing answers; it starts and builds nothing. `--stop` stops it. The daemon is given a **session of its own** (`setsid`), so it outlives the shell that started it — a background job started with `nohup` alone dies with its starting shell's process group. One daemon per checkout, keyed by its path; socket, pid file and log live under **`TDDY_INDEX_RUNTIME_DIR`** (default `$TMPDIR`) because an AF_UNIX path cannot hold a worktree path plus a subdirectory. **`TDDY_INDEX_DAEMON_BIN`** names a prebuilt daemon to run instead of building and running `target/debug/tddy-index-daemon` — a release build, or a copy outside `target/`, so rebuilding the checkout does not replace the binary a long restructure is using; nothing is built when it is set, and a path that is not an executable file is an error, never a fall back to the debug build. |
| `./run-vm-testkit` | Warm the **`tddy-vm-testkit`** image cache under `tmp/.tddy` so the VM-backed cgroups production tests don't pay for it. `--status` reports what is cached, bakes nothing. Requires **`TDDY_CLOUDINIT_BASE_IMAGE`** (exported or in `.env`) pointing at a cloud image **already on disk** — nothing is ever downloaded. First run bakes three chained images and takes hours; later runs are a boot plus an incremental `./release`. See [docs/ft/vm/tddy-vm.md](docs/ft/vm/tddy-vm.md) § VM testkit. |

### Commands

`./dev` runs a command in the nix dev shell (`--profile ./.nix-profile`), which brings bun, node and the tools around
the build. The scripts that build or test Rust call Bazel, which brings its own toolchain and needs no nix.

| Action | Command |
|--------|---------|
| Dev shell | `./dev` — enter nix dev shell with a GC-rooted profile. With args, runs the command inside the shell (e.g. `./dev bun run build`) |
| Build | `scripts/bazel-run.sh build //packages/<pkg>:all` — **scope it**, see [Verification](#verification-scope-it-locally-run-it-in-full-on-ci). Full-workspace builds belong on CI |
| Release | `./release` — optimized production build (output: `target/release/tddy-coder`, `target/release/tddy-tools`, `target/release/tddy-daemon`, `target/release/tddy-supervisor`, `target/release/tddy-remote-git-repo`, `target/release/tddy-askpass`, `target/release/tddy-session-sync`, `target/release/tddy-sandbox-runner`). `./release --desktop` adds the `tddy-web` bundle and the Tauri application, which is what `./install --desktop` expects to find |
| Test | `./test -p <pkg>` or `./test -- test_name` — **scope it to the packages you touched**, see [Verification](#verification-scope-it-locally-run-it-in-full-on-ci). A bare `./test` runs everything and is a CI job, not a local one. Output is also written to `.verify-result.txt` |
| Clean | `./clean` — `rm -rf target/debug`, the binaries Bazel staged; the caches are `scripts/bazel-cache-gc.sh`'s and `bazel clean` empties the build tree |
| Lint | `scripts/bazel-lint.sh //packages/<pkg>:all` — scoped; the workspace-wide run is CI's |
| Format | `scripts/bazel-lint.sh --fix-format` |
| Run CLI | `scripts/bazel-run.sh run //packages/tddy-coder-cli:bin-tddy-coder -- --goal plan` (reads feature from stdin) |
| Web install | `./dev bun install` — workspace JS deps (includes **`@zed-industries/codex-acp`** for **`./install`**) |
| Web test | `scripts/bazel-run.sh test //packages/tddy-ui-web:unit` — one package's unit tests; `//packages/<pkg>:component-<n>` is one group of its Cypress component specs. **Scope it to the packages you touched**; all of them together are a CI job, not a local one |
| Web build | `scripts/bazel-run.sh build //packages/tddy-web:dist` — the dashboard bundle |
| Storybook | `./dev bun run storybook` — dev server at http://localhost:6006; under Bazel, with no `bun install`: `scripts/bazel-run.sh run //packages/tddy-storybook:dev` (same port; serves the workspace's sources, so edits hot-reload — [bazel.md](docs/dev/guides/bazel.md#the-web-packages)) |
| Cypress component | one spec of tddy-web with bun: `./dev bun run cypress:component --spec cypress/component/<name>.cy.tsx`; a group of specs: **Web test** above |
| Cypress e2e | `./dev bun run cypress:e2e` (from root or `packages/tddy-web`; builds Storybook, serves on ephemeral port, runs tests) |

### Bun Workspace

Bazel builds and tests the web packages (`packages/tddy-*-web` and the others in the root `workspaces`), on CI and
locally: see the **Web** rows above. Bun installs the packages for the dev servers, Storybook and a single Cypress
spec. **Never use npm or yarn**: `bun.lock` decides the versions, and `pnpm-lock.yaml` is derived from it for
Bazel. A host that may not reach the public npm registry uses its private one, which is set on the host and never in
this repository, and nothing falls back to the public one
([bazel.md § The npm registry of a host](docs/dev/guides/bazel.md#the-npm-registry-of-a-host)). Bun and node come from
the nix dev shell.

**Running bun/node with nix**

Either enter the shell first, or run commands via `./dev`:

```bash
./dev                    # Enter shell, then: bun install, bun run storybook, etc.
./dev bun install        # One-off: install deps
./dev bun run storybook  # One-off: start Storybook
```

**Setup**
```bash
bun install   # From repo root; installs all workspace deps
```

**Build**
```bash
bun run build                    # tddy-web app → dist/
bun run build-storybook          # Static Storybook → storybook-static/
```

**Tests**
```bash
bun run cypress:component        # Cypress component tests (Button, etc.)
bun run cypress:component:debug  # Same, with DEBUG=cypress:*
bun run cypress:e2e              # Builds Storybook, serves on ephemeral port, runs e2e tests
```

**Storybook**
```bash
bun run storybook                # Dev server at http://localhost:6006
```

All commands can be run from repo root (they use `--filter tddy-web`) or from `packages/tddy-web`.

### LiveKit Testkit (tddy-livekit, tddy-livekit-testkit)

Tests can reuse a running LiveKit container instead of starting one per run. Speeds up repeated test execution.

**Start or reuse a server:**
```bash
./run-livekit-testkit-server   # Reuses container "tddy-livekit-testkit" if running; prints LIVEKIT_TESTKIT_WS_URL=ws://127.0.0.1:PORT
```

The script reuses the same container (`tddy-livekit-testkit`) across runs. No new container is created on each invocation.

**Run tests against it:**
```bash
export LIVEKIT_TESTKIT_WS_URL=ws://127.0.0.1:PORT   # Use port from script output
scripts/bazel-livekit.sh                                            # every suite that needs a server
scripts/bazel-livekit.sh //packages/tddy-livekit-compat-tests:all   # one package's
```

Or: `eval $(./run-livekit-testkit-server | grep '^export ')` then run tests.

`./test` leaves these suites out. Without the variable, `scripts/bazel-livekit.sh` starts one server for the run and
stops it at the end.

## Agents and models

Every session pairs one agent harness with one model family, and the pairing is fixed:

| Harness (`session_type`) | Runs only | Never |
|---|---|---|
| Claude Code (`claude-cli`) | Claude models: Opus, Sonnet, Haiku, Fable | a GPT or GLM model |
| Codex (`codex-cli`) | GPT models | a Claude or GLM model |
| Cursor (`cursor-cli`) | GLM (`glm-5p3-flash`, the `#glm` model) | a Claude or GPT model through Cursor |

Composer in Cursor is the one exception, and only when the invocation carries the explicit `#composer` tag.

When the agent or model for a session is not specified and project guidance (skills, this file, memory) does not settle it, **ask the operator before starting**. Never fall back to another model because the preferred one is not listed on a host (`glm-5p3-flash` is unlisted by design). See [`behaviour-modifiers`](.agents/skills/behaviour-modifiers/SKILL.md) § *Agent ↔ model pairing*.

## Decisions — no operator approval gates

Operator decision, 2026-12-25. **No workflow stops to wait for the operator's approval.** Where a
command or skill used to present something and wait — the streak map, a PRD, a changeset, the step-6e
acceptance-test review, a link or topology change, a merge plan, a drafted disagreement reply, a
planned-scope deferral, a TODO gate, a claimed code issue, a snapshot `build-local`, a force-push over
a reviewed PR — **the agent decides, or its orchestrator decides for it when it has one**, and the
work goes on.

- **Record every such decision in the PR description under `## Decisions`**: what was decided, the
  alternatives, and why. A node's changeset checkbox that used to read `USER REVIEW` is checked off by
  the agent that took the decision, naming it there.
- **A worker with an orchestrator sends the decision in its report** (`tddy-tools send`); the
  orchestrator may overrule it. The operator is assumed to be only in the orchestrator's session:
  nothing relies on them reading a worker's view, and what truly needs them (a credential, a path
  grant, a choice this file reserves for them) is named by the orchestrator in its own replies, with
  what to do and where.
- **Landing is the orchestrator's, with no operator approval**: once green and mergeable, a
  standalone PR (base master) lands with `gh pr merge <N> --auto --squash`, and a stack lands bottom-up
  with `gh stack merge`. A worker never merges. Not with an `#automerge` comment: `master` gets no run for
  what that merges ([ci.md § Automerge](docs/dev/guides/ci.md#land-with-gh-pr-merge---auto-not-with-the-comment)).
- **Decide for the fastest safe path to master**: take your own recommendation, finish the work rather
  than defer it, and fix rather than park.
- **The hard safety rules stay and are never decided away**: never `--no-verify`, never commit
  secrets, never `#forcemerge`, never `gh stack unstack`, and every rewriting push is leased
  (`--force-with-lease` with the expected SHA, never a bare `--force`). The `NEVER` list below holds
  too.

## Judgment Boundaries

**NEVER**
- Add fallbacks without explicit developer consent — fallbacks make the system unsafe
- Use direct stdout/stderr (e.g. `println!`, `eprintln!`) in code paths that run under the TUI — it corrupts the ratatui display
- Create code branches in production code that only work in test environment
- Use `--no-verify` flag when committing or pushing
- Commit secrets, tokens, or `.env` files
- Modify `packages/*/docs/` directly — use changeset workflow via `docs/dev/1-WIP/`
  (**one exception**: `packages/*/docs/code-issues/` records, which `/analyze-code-issues` and
  `/green` write straight in — they are standing measurements with their own reconciliation
  contract, and routing one through a changeset would delete it at the next wrap)

**ASK** — your orchestrator when you have one (it decides, or names the item to the operator in its
own reply); the operator otherwise. See [Decisions](#decisions--no-operator-approval-gates).
- Before adding external dependencies
- Before deleting files (not a superseded draft the running workflow itself wrote)

**ALWAYS**
- Challenge the developer's decisions — present alternatives and reasoning
- Developer is in charge of the code — do not replace parts of the system unless consented or requested
- Mark temporary or non-production code with FIXME or TODO annotations
- Clearly mark failing tests or unfinished parts in summaries with visual indicators

## Agent Verification (Terminal Output)

**Known issue:** Cursor's agent may not capture terminal command output (see [forum](https://forum.cursor.com/t/agent-doesnt-capture-terminal-output/143161)).

**Workarounds:**
1. **Legacy Terminal:** Cursor Settings → search "Legacy Terminal" → enable, then test in a new chat.
2. **Verify script:** Run `./verify` — writes the Bazel test output to `.verify-result.txt`. Agent can read that file for verification evidence.

**When claiming tests pass:** Run the **scoped** gate for the packages you touched — `./test -p <pkg>`, which also writes `.verify-result.txt` — then read that file to confirm. Do not claim success based on exit code alone when output is not visible, and do not claim whole-workspace green from a local run: that answer comes from CI via `scripts/ci-status.sh` (see [Verification](#verification-scope-it-locally-run-it-in-full-on-ci)).

## Demo Plans (tddy-coder)

When a feature includes a demo (e.g. `demo-plan.md`), the demo must run **via a pre-made shell script** that launches the app in its own terminal window.

- **Do** create a `demo.sh` script in the plan directory that runs the app in a separate terminal (e.g. `open -a Terminal` on macOS, `gnome-terminal` on Linux).
- **Do not** run interactive commands directly (e.g. `scripts/bazel-run.sh run …`) — that would share stdin/terminal with the parent and cause freezes.
- When the user chooses Run, the agent executes the demo script using tools (Bash). The script handles launching the app in its own window.

## Cross-Cutting Guides

- [Testing practices](docs/dev/guides/testing.md) — anti-patterns, unit/integration/production test guidelines
- [Technology stack](docs/dev/guides/tech-stack.md) — core technologies, integration patterns
- [Changelog and changeset hygiene](docs/dev/guides/changelog-merge-hygiene.md) — one file per entry in `changelog/`, `changesets/`; no index
- [Continuous integration](docs/dev/guides/ci.md) — what each PR check runs, how to query results, what the gate deliberately skips
- [Flat dependencies](docs/dev/guides/flat-dependencies.md) — deep → deep edges need an `:api` (Bazel) or stay out of production code; `tools/flat-dependencies/guard_test.py` + its frozen `LOCKED_ROWS` lock enforce it; one file per row under `tools/flat-dependencies/allowlist/`, and cutting a row deletes its file

## Documentation Hierarchy

- `packages/*/docs/` — Technical implementation (HOW) per package
- **`packages/*/docs/code-issues/`** — **Standing analyzer and structural findings**, one file per
  issue, named `<category>-<file-slug>[-<symbol>].md` with **no date** (a finding is a property of
  the code, so a re-run updates the file that already names that symbol). Written by
  `/analyze-code-issues`, read by planning **Step 2b**. An issue carrying `**Claimed by:** #NNN` has
  a PR already in flight to fix it — a change landing in that code **decides** (the agent, or its
  orchestrator) whether to proceed and add to the debt, wait for that PR, or narrow scope, and records
  the choice in the PR's `## Decisions`. **Deleted at wrap once
  closed** — with the final measurement recorded in the change-history entry first — so the listing
  is always the open set; a **partly** fixed record is narrowed, never deleted. Policy:
  [`deferred-work`](.agents/skills/deferred-work/SKILL.md)
- `docs/ft/` — Product requirements (WHAT) by product area
- `docs/dev/1-WIP/` — Active changesets (cross-package deltas)
- `docs/dev/changesets/` — Cross-package changeset history: **one file per changeset**, `YYYY-MM-DD-<slug>.md`. Add a new file; never append to an existing one, and never add an index
- `docs/dev/guides/` — Cross-cutting technical guides
- **`plans/`** (repo root, optional) — Persisted **grill-me** **Create plan** output (the brief: problem, Q&A, analysis, preliminary plan) for version control in the working copy. Use a descriptive basename, e.g. **`plans/<feature-slug>-grill-me-brief.md`**. If a feature PRD or guide in **`docs/ft/`** specifies a different path under the repo, use that instead. If nothing is specified, default to **`plans/<SOME-PLAN-NAME>.md`** (replace `<SOME-PLAN-NAME>` with a stable, human-readable label for the effort). Session-scoped **`artifacts/grill-me-brief.md`** remains the runtime path during the session; **`plans/`** is the documented convention for copying or checking in the same content for the team repo.

<!-- CODEGRAPH_START -->
## CodeGraph

In repositories indexed by CodeGraph (a `.codegraph/` directory exists at the repo root), reach for it BEFORE grep/find or reading files when you need to understand or locate code:

- **MCP tool** (when available): `codegraph_explore` answers most code questions in one call — the relevant symbols' verbatim source plus the call paths between them, including dynamic-dispatch hops grep can't follow. Name a file or symbol in the query to read its current line-numbered source. If it's listed but deferred, load it by name via tool search.
- **Shell** (always works): `codegraph explore "<symbol names or question>"` prints the same output.

If there is no `.codegraph/` directory, skip CodeGraph entirely — indexing is the user's decision.
<!-- CODEGRAPH_END -->
