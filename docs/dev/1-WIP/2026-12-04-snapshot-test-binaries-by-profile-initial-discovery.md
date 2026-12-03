# Initial Discovery: Test binaries found by profile (#snapshot 1/4)

**Changeset**: [2026-12-04-snapshot-test-binaries-by-profile.md](./2026-12-04-snapshot-test-binaries-by-profile.md)
**Scope note**: pass 1 surveyed the whole n37 work item (all four #snapshot nodes); nodes 2–4 carry their own discovery files with the passes that concern them.
**Date**: 2026-12-04
**Passes**: 2

## Combined Conclusions

- **CI builds no release binary today.** `ci.yml` `Rust build` runs `./dev cargo build --workspace
  --bins --examples --locked` (debug) on `ubuntu-latest`; `Rust build (arm64)` runs the same on
  `ubuntu-24.04-arm` and **uploads nothing**. No job runs `./release` or `--release`. No macOS job
  exists in any workflow.
- **Two artifacts already carry built binaries**, both debug, both kept 1 day:
  `rust-fixture-bins` (what tests exec by path, staged into `target/debug/` by each test job) and
  `tddy-dist` (the `recipes::deployed_binaries` set + `install`, `daemon.yaml.production`,
  `supervisor.yaml.production`, `apparmor-tddy-daemon`, and `nix-closure.tar.gz`).
- **CI binaries are not portable.** They link inside the nix dev shell, so their ELF interpreter
  and RPATH are `/nix/store/...` paths of the runner. `tddy-dist` works around this by shipping the
  loader closure as a tarball (`ci.yml` "Pack the loader closure…"). nixpkgs is `nixos-unstable`
  (`flake.nix:5`), so its glibc is likely newer than Ubuntu 24.04's 2.39 — a patchelf'd binary
  must be smoke-run on stock distros to prove it loads.
- **The web bundle is built by a different workflow.** `web.yml` `Web build` runs
  `bun scripts/web-ci.ts build` and uploads nothing. `packages/tddy-web/dist` is the daemon's
  served bundle (`publish.sh` copies it to `/usr/share/tddy/web`).
- **"The gate" spans two workflows.** The `master` ruleset requires `Rust lint`, `Rust build`,
  `Rust tests` (ci.yml) and `Web build`, `Web lint`, `Web tests shard 1/3..3/3` (web.yml)
  (`docs/dev/guides/ci.md` § Making the checks required). A publisher must see both workflows'
  results for one SHA.
- **Concurrency on master cancels in flight.** `ci.yml` group
  `ci-${{ github.workflow }}-${{ github.head_ref || github.ref_name }}` with `cancel-in-progress:
  true` applies to master pushes too, so a quick second merge cancels the first run — a publisher
  must refuse to move `snapshot` backwards.
- **Caches: only master writes.** Every `Swatinem/rust-cache` and the nix cache save only on
  `refs/heads/master`; PRs restore master's copy. Master switching to release would starve PRs
  unless master keeps a debug compile as cache feed (operator decision: keep a cache-feed job).
- **Tests exec workspace binaries by literal `target/debug/` path.** 122 references in 81 `.rs`
  files across 23 packages (top: tddy-session-lifecycle 18, tddy-daemon-sandbox 8,
  tddy-daemon-rpc 8, tddy-e2e 7). Most common shapes:
  `PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/tddy-tools")` (×22),
  `manifest_dir.join("../../target/debug/tddy-acp-stub")` (×12), `.../tddy-sandbox-runner` (×8).
  One helper already exists: `packages/tddy-agent-launch/tests/support/mod.rs:36` `built_binary`.
  Some hits are **not** exec-by-path: fake scripts written into a temp `<dir>/target/debug/` and
  `dev.daemon.yaml`'s `allowed_tools: target/debug/tddy-coder` (dev config, resolved by
  `resolve_tool_path`). Those stay.
- **TS/JS fixtures do the same**: `packages/tddy-web/cypress.config.ts:55-57` (prefers debug over
  release), `packages/tddy-web/cypress/scripts/run-auth-e2e.mjs:22`,
  `packages/tddy-rust-typescript-tests/tests/echo-unary.test.ts:23`. `web.yml` builds
  `tddy-coder` and `examples/echo_server` debug for the shards that need them.
- **`./release` package list** (13 `-p`): tddy-coder-cli, tddy-tools-cli, tddy-sandbox-darwin,
  tddy-sandbox-app, tddy-sandbox-runner, tddy-daemon, tddy-supervisor, tddy-remote-git-repo-cli,
  tddy-askpass, tddy-session-sync-cli, tddy-index-daemon, tddy-ios-emulator, tddy-git-clone. No
  `[profile.release]` section in the root `Cargo.toml`.
- **Source of truth for the shipped set** is `install`'s `INSTALLED_BINARIES` (line 1356:
  tddy-daemon tddy-coder tddy-tools tddy-remote-git-repo tddy-askpass tddy-session-sync
  tddy-sandbox-runner tddy-index-daemon tddy-ios-emulator tddy-git-clone, plus tddy-supervisor
  under `--systemd`). The TODO
  [2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md](../todo/2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md)
  records eight restatements; the snapshot must derive from `install`, not add a ninth.
- **`.deb` packaging lives only in `publish.sh`**, fused with an rsync upload; needs `dpkg-deb`,
  and `codex-acp` from `node_modules/@zed-industries/codex-acp-<os>-<cpu>`.
- **Tauri Linux is unverified.** `release --desktop --installers` builds `deb`/`appimage` on Linux;
  [2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md](../todo/2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md)
  says "Linux is entirely unverified: the flake.nix WebKitGTK inputs, the deb/appimage bundle
  targets, cargo build --workspace and CI on Linux".
- **No GitHub release exists yet** (`gh release list` is empty). Repo `uppin/tddy-coder`, public.
- **CI script tests** are bun tests under `scripts/*.test.ts`, run by `Generated code` → "CI script
  tests"; `scripts/web-workflows.test.ts` already asserts workflow structure by regex over the YAML
  text. No `actionlint` in `flake.nix`; adding it would be a new dependency.
- **`workflow_run` constraint** (ci.md § VM tests): GitHub always takes a `workflow_run` workflow
  from the default branch. For a master-only publisher that is harmless, but its file cannot be
  exercised from a PR — the decision logic must live in a tested script.

## Exploration 1

### Sequence

1. `ls .github/workflows/` — automerge, build-gate, ci, forcebuild, storybook, vm-tests, web.
2. Read `release`, `publish.sh` in full — binary list, desktop/installers flags, deb layout.
3. Grep-outlined `docs/dev/guides/ci.md`; read § VM tests, § Where the deployed binaries come from,
   § arm64, § Caching and the 10 GB budget, § Prebuilt libwebrtc, § Making the checks required,
   § Draft PRs, § Forks.
4. Read `ci.yml` header (triggers, concurrency, permissions, env) and jobs `rust-build`,
   `rust-build-arm64`, `generated-code`; grepped every job/needs/upload/if line.
5. Read `build-gate.yml` in full.
6. Read `web.yml` header + `build` job, and the shard's Rust fixture build steps (lines 160–212).
7. `gh release list` (empty), `gh repo view` (uppin/tddy-coder, PUBLIC).
8. `grep -n INSTALLED_BINARIES install`, `--build` handling.
9. `scripts/web-workflows.test.ts` head — workflow-structure test style.
10. `flake.nix` grep for actionlint / patchelf / nixpkgs url.
11. `grep -rl 'target/debug' packages --include='*.rs'` per-package counts and most common lines;
    same for TS/JS; `grep fn built_binary|workspace_bin|...`.
12. TODO scan: `grep -l -iE 'github release|ci\.yml|\./release|target/debug|release build|publish\.sh|\.deb' docs/dev/todo/*`;
    read the shipped-binary-set, release-comments, target-disk and Tauri-desktop entries.
13. Code-issue scan: `grep -rl 'target/debug|workspace_bin|bin_path' packages/*/docs/code-issues`
    — one unrelated hit (`tddy-worktree-service/docs/code-issues/oversized-file-service.md`).

### Inspected files (excerpts)

- `ci.yml:11-39` — triggers `pull_request`, `push: branches: [master]`, `workflow_dispatch`;
  concurrency cancel-in-progress; `permissions: contents: read, checks: write, pull-requests: read`.
- `ci.yml:685-819` `rust-build`: cargo cache `shared-key: build`, `save-if: master`; stages
  `fixture-bins` (tddy-coder tddy-tools tddy-daemon tddy-demo tddy-demo-tui tddy-acp-stub
  tddy-sandbox-runner tddy-remote-git-repo tddy-askpass tddy-index-daemon + examples/echo_server)
  and `dist` (tddy-supervisor tddy-daemon tddy-coder tddy-tools tddy-remote-git-repo tddy-askpass
  tddy-session-sync tddy-sandbox-runner tddy-index-daemon tddy-ios-emulator tddy-git-clone +
  install files + nix closure).
- `ci.yml:821-867` `rust-build-arm64`: `ubuntu-24.04-arm`, nix cache keyed with `runner.arch`,
  `shared-key: build-arm64`, build only.
- `ci.yml:869-922` `generated-code`: "CI script tests" step lists eleven `scripts/*.test.ts`.
- `build-gate.yml` — non-`pull_request` events always build.
- `web.yml:170-176` — `./dev cargo build --locked -p tddy-coder-cli --bin tddy-coder`,
  `./dev cargo build --locked -p tddy-livekit --example echo_server`.
- `packages/tddy-web/cypress.config.ts:55-57` — `release`/`debug` candidates, debug preferred.
- `release:62-75` — the 13-package `cargo build --release`; `--desktop`, `--installers`.
- `publish.sh:62-65` verifies 9 release binaries; `:119-128` installs them + codex-acp into the deb.

### Grep / glob

- `target/debug` in `packages/**/*.rs`: 81 files / 122 lines (per-package counts above).
- `target/debug` in `packages/**/*.{ts,tsx,js,mjs}`: `echo-unary.test.ts:23`,
  `run-auth-e2e.mjs:22`, `cypress.config.ts:56`, and `toolShortcuts.test.ts` (string fixtures for
  a path parser — unrelated).
- `debug_assertions` in `packages/**/*.rs`: 3 hits (to be read in node 2 for release-only behaviour).

### Findings

See Combined Conclusions.

## Exploration 2 — exec-by-path call sites and where the helper lives

### Sequence

1. `grep -rn 'target/debug' packages --include='*.rs' | grep -v '^\s*//'`, minus the three common
   shapes — to separate exec-by-path sites from string fixtures.
2. Read `packages/tddy-agent-launch/tests/support/mod.rs:30-45` (`built_binary`).
3. `ls packages | grep -iE 'test|kit|fixture|support'`; read `packages/tddy-testing-commons/Cargo.toml`
   and `src/lib.rs` head.
4. Read `ci.yml:397-445` (e2e shard: fixture install + `nextest --extract-to "$PWD" --workspace-remap "$PWD"`).
5. `grep -n members -A4 Cargo.toml` — the workspace lists members explicitly.

### Findings

- **Exec-by-path sites** (the ones node 1 converts), by shape:
  - `PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/<bin>")` — tddy-tools (×22),
    tddy-sandbox-runner (×8), tddy-demo-tui (×2: `tddy-sandbox-darwin/tests/sandbox_runner_behavior_acceptance.rs:37`,
    `tddy-session-lifecycle/tests/sandbox_behavior_acceptance.rs:52`), tddy-coder
    (`tddy-daemon-sandbox/tests/action_sandbox_acceptance.rs:172`).
  - `manifest_dir.join("../../target/debug/tddy-acp-stub")` (×12).
  - `workspace_root.join("target/debug/<bin>[.exe]")` — `tddy-integration-tests/tests/{acp_backend_acceptance,codex_acp_backend,acp_host_bridge_acceptance,opencode_acp_backend,tddy_coder_acp_agent_acceptance}.rs`,
    `tddy-e2e/tests/pty_clarification.rs:16` (tddy-demo).
  - `.join("../../target/debug")` then `.join(name)` — `tddy-agent-launch/tests/support/mod.rs:38`
    (`built_binary`), `tddy-daemon-rpc/tests/in_jail_conversation_acceptance.rs:495`.
  - `tddy-session-lifecycle/tests/acceptance_daemon.rs:230` — `env::var(..).unwrap_or_else(|_| "target/debug/tddy-daemon")`.
- **Not exec-by-path — stay as they are**: `allowed_tools` path strings and their parsers
  (`tddy-agent-launch/src/start_request_checks_unit_tests.rs`, `tddy-daemon-kernel/src/config.rs`,
  `tddy-spawn/src/*`, `tddy-daemon-rpc/tests/rpc_handlers_acceptance.rs:248`,
  `tddy-session-lifecycle/tests/acceptance_daemon.rs:34`,
  `resume_session_requires_a_recorded_tool_path.rs:39`), build-output fixtures of example workspaces
  (`tddy-build-rust`, `tddy-actions`, `tddy-session-catalog`, `tddy-code-analysis`,
  `tddy-index-daemon/src/tree_changes.rs:202`), `target/debug.log` in `tddy-subagent-worktree`,
  dev-script contracts in `tddy-e2e/src/`, and prose.
- **TS/JS exec-by-path**: `packages/tddy-web/cypress.config.ts:55-57`,
  `packages/tddy-web/cypress/scripts/run-auth-e2e.mjs:22`,
  `packages/tddy-rust-typescript-tests/tests/echo-unary.test.ts:23`. `toolShortcuts.test.ts` is a
  path-parser fixture — stays.
- **Where the helper lives**: `tddy-testing-commons` depends on tddy-core, tddy-sandbox-darwin,
  tddy-sandbox-runner and tddy-service — too heavy to become a dev-dependency of every package that
  execs a binary, and tddy-sandbox-darwin / tddy-sandbox-runner tests would dev-depend on a crate
  that depends on them. A dependency-free crate is the fit.
- **The e2e archive keeps the layout**: nextest extracts to `$PWD` with `--workspace-remap "$PWD"`,
  so test executables run from `<checkout>/target/debug/deps/` — the same place a profile derived
  from `current_exe()` points at, and where CI installs the fixture binaries today.
- **Workspace members are explicit** (`Cargo.toml:3`): a new crate needs a `members` line.
