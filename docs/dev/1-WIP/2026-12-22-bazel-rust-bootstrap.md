# Changeset: Bazel for the Rust crates — add a Bazel build beside cargo, starting with tddy-fs

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — new toolchain + crate_universe over the whole Cargo.lock, a Starlark macro every later node uses, an acceptance runner, a host proxy whose behaviour under crate_universe is unverified
**Snapshot mode:** full
**PR**: [#1292](https://github.com/uppin/tddy-coder/pull/1292) · **Branch**: `feature/bazel-rust/bootstrap` · **Title**: `build(bazel): add a Bazel build beside cargo, starting with tddy-fs (#bazel-rust 1/11)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-bootstrap-initial-discovery.md`](./2026-12-22-bazel-rust-bootstrap-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — **informs, not resolved.** Its § 2 analysis (crate_universe, build scripts, `CARGO_MANIFEST_DIR`, `CARGO_BIN_EXE_*`) is the basis of this node's macro and of what the streak leaves out; its PoC proposal is partly delivered by `#bazel-rust`. No node deletes it.

## Affected packages

- [`tddy-fs`](../../../packages/tddy-fs/) — new `packages/tddy-fs/BUILD.bazel`
- Repository root — `MODULE.bazel`, `.bazelversion`, `.bazelrc`, `REPO.bazel`, `BUILD.bazel`, `bazel/`, `scripts/bazel-acceptance.sh`, `docs/dev/guides/bazel.md`, `AGENTS.md` (one paragraph), `.gitignore`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-bootstrap.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-bootstrap.md)
- Guide (delivered by n1): `docs/dev/guides/bazel.md`
- Background: [`docs/dev/todo/2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md)

## Summary and background

Bootstraps Bazel as a second, host-only build of the Rust workspace, next to nix + cargo: `.bazelversion`, `MODULE.bazel` with rules_rust and crate_universe resolving the real `Cargo.lock`, a `.bazelrc` whose disk cache is shared by every worktree on the host, the `tddy_rust_crate` macro, the acceptance runner every node is checked with, the developer guide, and the first crate — `tddy-fs`, the crate nearly every later crate depends on.

The streak `#bazel-rust` adds Bazel as a second build of the Rust workspace, beside nix + cargo, for this
host only: no CI job, nothing in the cargo build changes, and Bazel needs no nix. It goes up the real
dependency graph (`cargo metadata`) wave by wave, one Cargo package to one Bazel build target plus its
test targets, and leaves protobuf codegen beyond `tddy-rpc`, LiveKit/webrtc, Tauri, VMs, sandboxes and
tests needing external binaries, containers or a nix shell for later, each recorded as a TODO.

## Responsibility

- `.bazelversion` — Bazel **9.3.3**
- `.bazelrc` — `--incompatible_strict_action_env`; shared disk cache `~/.cache/bazel-disk-cache` with `--experimental_disk_cache_gc_max_size=10G` and `--experimental_disk_cache_gc_max_age=30d`; shared repository cache `~/.cache/bazel-repository-cache` (orchestrator, 2026-12-22); `--experimental_convenience_symlinks=ignore`; `test --test_output=errors`; `try-import %workspace%/user.bazelrc`
- `REPO.bazel` — `ignore_directories` for `target`, `**/node_modules`, `.worktrees`, `.nix-profile*`, `tmp`
- `MODULE.bazel` — `bazel_dep(rules_rust 0.75.0)`, `rust.toolchain(versions = ["1.94.1"], edition = "2021")`, `crate.from_cargo(name = "crates", cargo_lockfile = "//:Cargo.lock", manifests = ["//:Cargo.toml"], supported_platform_triples = <4 host triples>)` — *amended in green:* only the root manifest (rules_rust finds and watches the members), and `MODULE.bazel.lock` git-ignored, not committed (see *Decisions*)
- root `BUILD.bazel` — exports `Cargo.toml` and `Cargo.lock`
- `bazel/BUILD.bazel` + `bazel/rust.bzl` — macro `tddy_rust_crate(name, deps, dev_deps, crate_features, bins, excluded_tests, unit_test_skips, ...)`: a `rust_library` named after the package (crate name with `_`), a `rust_binary` `bin-<name>` per `[[bin]]` (the package-named target is the binary for a bin-only package), a `<pkg>-unit` `rust_test` for in-crate tests, one `test-<stem>` `rust_test` per `tests/*.rs` (support modules under `tests/<dir>/` as extra srcs), third-party deps from `@crates//:defs.bzl` `all_crate_deps(...)`, package files as `compile_data`/`data`, and `CARGO_MANIFEST_DIR` resolvable at test run time
- `scripts/bazel-acceptance.sh` — the acceptance runner (see *Acceptance tests*)
- `bazel/acceptance/bootstrap.txt` — this node's acceptance list
- `packages/tddy-fs/BUILD.bazel`
- `docs/dev/guides/bazel.md` — the guide (install, cache, proxy, conventions, the acceptance runner, `bazel clean --expunge` before deleting a worktree), plus one Toolchain paragraph in `AGENTS.md` linking it, and `.gitignore` entries (`/user.bazelrc`, `/bazel-*`)
- Cause TODOs for the 78 crates the streak leaves out (one file per cause) — see *Scope*
- `packages/tddy-fs/src/testing.rs` — the guard walk counts a symlink to a `.rs` file as a file (Bazel runfiles are symlinks), with a cargo test in `tests/direct_disk_io.rs` (*added in green*, a Bazel-required code change)
- `scripts/bazel-acceptance.sh` — passes `USE_BAZEL_VERSION` from `.bazelversion` and `--nohome_rc` (*added in green*)
- `.agents/skills/migration-to-bazel/SKILL.md` — **creates** the migration skill: how a crate moves to Bazel in this repo (the macro, the acceptance list, exclusions and their TODOs, the proxy, the shared cache), seeded with this PR's lessons learned — anything that was not fluent: surprises, workarounds, dead ends, wrong premises in this plan (operator requirement, 2026-12-22)

## Boundaries

- No other crate's `BUILD.bazel`.
- No CI job, workflow or `ci-web-only.ts` change (operator: Bazel runs on this host only).
- No change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev` or `.cargo/config.toml`.
- No protoc / protobuf module (that is `#bazel-rust 6/11`).
- No `cargo-bazel-lock.json`: crate_universe resolves from `Cargo.lock` itself, so Bazel cannot drift from cargo.

## Placement

**Streak:** `#bazel-rust` — n1 of 11
**Unit:** stack `bootstrap` — position 1 of 11 (**n1** · n2 · n3 · n4 · n5 · n6 · n7 · n8 · n9 · n10 · n11)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally (the paths are Bazel and docs files plus Rust packages; `ci-web-only.ts` classifies them `full`)
**Why stacked:** root of the stack: every other node needs its `MODULE.bazel`, macro and runner

## Dependencies

None — this is the stack root. Nothing in the streak is below it.

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/bootstrap.txt`, the acceptance list below, and `scripts/bazel-acceptance.sh`, the runner (fully implemented: it is the test harness every node uses);
- the TODO file of every crate whose tests the list marks `excluded`, and the cause TODOs for the 78 crates the streak leaves out.

It fails because there is no `MODULE.bazel` yet: `bazel` refuses to run. `/green` then adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 1 of 9
**Greenable independently:** yes — it depends on nothing
**Concurrent with:** none
**Blocks:** n2, n3, n4, n5, n6, n7, n8, n9, n10, n11

The streak's dependency edges (all behaviour needs):

    n2 ⇐ n1
    n3 ⇐ n1
    n4 ⇐ n1, n2
    n5 ⇐ n1, n2, n3, n4
    n6 ⇐ n1, n2, n4
    n7 ⇐ n1, n3, n4, n5
    n8 ⇐ n1, n3, n4, n5, n7
    n9 ⇐ n1, n3, n6, n8
    n10 ⇐ n1, n3, n5, n7, n8, n9
    n11 ⇐ n1, n3, n4, n5, n6, n7, n8, n9, n10
    (every edge is a behaviour need: a Bazel target cannot build until the targets it depends on build)

Stack line n1 · n2 · n3 · n4 · n5 · n6 · n7 · n8 · n9 · n10 · n11 — waves 1 2 2 3 4 4 5 6 7 8 9 (never steps back). Order inside wave 2: n2 before n3 (n2 has 8 transitive dependents, n3 has 6); inside wave 4: n5 before n6 (5 vs 3).

## Scope

- [x] Bazel targets for `tddy-fs` through `tddy_rust_crate`, features as cargo resolves them
- [x] `bazel/acceptance/bootstrap.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [x] `scripts/bazel-acceptance.sh --all` still passes (no earlier node regressed)
- [x] Every excluded test recorded in its crate's TODO with the reason
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green
- [x] `.bazelversion`, `.bazelrc` (shared disk cache 10G/30d + shared repository cache), `REPO.bazel`, `MODULE.bazel` (lock git-ignored), root `BUILD.bazel`
- [x] `tddy_rust_crate` macro and `scripts/bazel-acceptance.sh`
- [x] crate_universe through the `:3080` proxy — proven from the proxy log, or the downloader rewrite documented
- [x] `docs/dev/guides/bazel.md` + `AGENTS.md` paragraph + `.gitignore`
- [x] Cause TODOs: protobuf/codegen build scripts, LiveKit/webrtc, Tauri, `tddy-workflow-recipes` source-tree build script, VM crates — each listing the excluded crates that reach that cause

## Technical changes

### State A

No Bazel file exists. `/usr/local/bin/bazel` is bazelisk v1.12.0, and with no `.bazelversion` it runs whatever is newest (9.4.0 today). The Rust build is nix + cargo only (`flake.nix` rust-bin stable = rustc 1.94.1, `protobuf` from nixpkgs, `~/.cargo/config.toml` replacing crates-io with the `:3080` proxy).

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/bootstrap.txt` passes on this host without nix: Bazel 9.3.3 via bazelisk, rules_rust 0.75.0 with rustc 1.94.1, crate_universe resolving `Cargo.lock` through the `:3080` proxy, `tddy-fs` built and its unit + 4 integration test targets green, every worktree sharing `~/.cache/bazel-disk-cache` (10 GB, 30 days). cargo, nix, `./test` and CI are unchanged and green.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps |
|---|---|---|---|---|---|
| [`tddy-fs`](../../../packages/tddy-fs/) | lib | 11 | 4 | `testing`, `tokio` | — |

### The crates proxy (operator requirement)

crate_universe runs `cargo` (splicing, `cargo metadata`, `cargo tree`) with an isolated `CARGO_HOME`
that copies the user's `~/.cargo/config.toml`, where `[source.crates-io] replace-with =
"crates-io-proxy"` points at `sparse+http://127.0.0.1:3080/index/`. Two paths have to go through the
proxy, and the node proves both from `~/.cache/crates-io-proxy/proxy.log` with an empty repository
cache (`--repository_cache=<fresh tmp dir>`):

1. **Resolution** — the splicing `cargo metadata` must request the sparse index from `:3080`.
2. **Downloads** — the `http_archive` per crate. When cargo-bazel resolves the source replacement, the
   URLs point at the proxy's `dl` template; when it does not, they point at `static.crates.io`.

If (2) bypasses the proxy, the host-only fix is a Bazel downloader rewrite
(`--downloader_config=~/.config/bazel/crates-proxy.cfg`, `rewrite static.crates.io/crates/(.*)
127.0.0.1:3080/…`) in the uncommitted `user.bazelrc`, documented in the guide — nothing machine
specific is committed, and a host without the proxy builds straight from crates.io. The checksums come
from `Cargo.lock`, so either path is verified. The result (which path, with log lines) goes in
*Validation results*.

### Without nix

`scripts/bazel-acceptance.sh` runs `bazel` under `env -i` with `PATH=/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin`
and refuses a `bazel` that resolves under `/nix`. The Rust toolchain comes from rules_rust; the C
toolchain is Bazel's auto-configured Xcode/CLT clang (`CC` unset, so a nix `CC` from a direnv shell
cannot leak into the cc toolchain detection).

## Implementation milestones

- [x] `BUILD.bazel` per crate; `MODULE.bazel` manifest lines switched for these crates
- [x] `bazel build` of every listed label green
- [x] `bazel test` of every listed test label green; anything that needs an external binary moved to `excluded` + TODO
- [ ] `scripts/bazel-acceptance.sh --all` green; CI green on the PR

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. Nothing new is written in
Rust: the acceptance is that the crates' **existing** tests run, unchanged, under Bazel.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build
and the existing tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier node's list; CI's cargo run proves the Bazel files broke
nothing in the cargo build. `tddy-fs/tests/direct_disk_io.rs` and every later `fs_port.rs` guard read `env!("CARGO_MANIFEST_DIR")` at run time: the macro must make that path resolve inside the test's runfiles (package files as `data`, manifest dir rewritten to the runfiles-relative package path). This node is where that is solved, because `tddy-fs` carries the first such test.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/bootstrap.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

`bazel/acceptance/bootstrap.txt`:

```
# build(bazel): add a Bazel build beside cargo, starting with tddy-fs (#bazel-rust 1/11)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/bootstrap.txt
build //packages/tddy-fs:tddy-fs
test  //packages/tddy-fs:tddy-fs-unit
test  //packages/tddy-fs:test-async_fs
test  //packages/tddy-fs:test-atomic_write
test  //packages/tddy-fs:test-conformance
test  //packages/tddy-fs:test-direct_disk_io
```

**Red (pass 2, commit 2):** `scripts/bazel-acceptance.sh bazel/acceptance/bootstrap.txt` → exit 2, `ERROR: Bazel 'build' must be invoked from within a workspace (below a directory having a MODULE.bazel file)` — there is no `MODULE.bazel` yet. The list validation passes (no excluded test). A negative check (an `excluded` line whose TODO is missing, an unknown directive) exits 1 before Bazel runs.

**Acceptance review (6e):** self-approved by the planner on the orchestrator's delegation (operator AFK, 2026-12-22), against its rules: every label is one of this node's crates' library / binary / in-crate test / `tests/*.rs` targets; every left-out test is `excluded` with a TODO naming it and the reason; nothing outside the minimal Bazel layer. **Unit/integration red:** none to write — the crates' existing tests are the acceptance, run by the `test` labels.

### Excluded tests

No test is excluded: every test file of this node's crates is planned as a Bazel test target.

## Decisions & trade-offs

- **Operator decisions (planning interview, 2026-12-22):** tests in scope are unit tests and integration tests that run on hexagonal ports / in-memory adapters (loopback inside the test process allowed), **including** the `fs_port.rs`-style guards that scan the crate's own `src/` (package files as test data); sandbox/process libraries build, their spawning tests are excluded with a TODO; disk cache capped at 10 GB; protoc via an 8th node (`#bazel-rust 6/11`); lib+bin packages map to `rust_library` + `rust_binary`; a crate whose third-party native build needs more than a crate_universe annotation is **excluded with a TODO and reported**, pre-approved.
- **Orchestrator direction (operator AFK, 2026-12-22):** keep the migration minimal — only a Bazel layer (`MODULE.bazel`, `BUILD.bazel`, `.bazelrc`, `.bzl`, scripts); restructure code only where Bazel really needs it, keeping cargo + nix + CI green; deps nix provides come through Bazel (rules_rust toolchain, BCR `toolchains_protoc`); at every fork take the recommended option and record it here; 6e self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is this node's "failing test": `build`/`test` labels that must pass, `excluded` test files with the TODO that records them. `scripts/bazel-acceptance.sh <list>` is the check; `scripts/bazel-acceptance.sh --all` re-checks every earlier node.
- **Green-phase decisions (worker, orchestrator delegation, 2026-12-22)** — each taken as the recommended option; the lessons behind them are in the [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) skill (operator requirement: every non-fluent step is recorded there in the PR that hit it):
  - **`manifests = ["//:Cargo.toml"]` only.** The plan's one-line-per-member list (switching a crate's line when it moves) is unnecessary: rules_rust reports only the workspace manifest is required and watches the members itself. Later nodes change no `MODULE.bazel` line to move a crate.
  - **`MODULE.bazel.lock` is git-ignored**, not committed: ~5 MB of generated crate_universe output that every `Cargo.lock` change on master would make stale with no CI job to refresh it, and every Bazel run would rewrite it in the tree. Alternative rejected: committing it (pins nothing `MODULE.bazel` + `Cargo.lock` don't already pin).
  - **The runner passes `USE_BAZEL_VERSION` and `--nohome_rc`.** bazelisk 1.12 on this host ignores `.bazelversion` in a `MODULE.bazel`-only workspace (it ran 9.4.0), and the host `~/.bazelrc` (Wix wrapper) overrides the repository cache and runs the server at `utility` QoS.
  - **Runfiles symlinks: fix the guard, not the layout.** `tddy_fs::testing` skipped symlinked files, so under Bazel every `fs_port.rs` guard scanned nothing and would pass vacuously. Changed the walk to count a symlink to a file as a file (directory symlinks still not followed), with a cargo test. Alternative rejected: copying package files into a tree artifact — the sandbox symlinks each input anyway.
  - **`CARGO_MANIFEST_DIR` for test targets only** is the package path relative to the runfiles root; non-test targets keep rules_rust's value. A compile-time use in a non-test target is a later node's problem, flagged in the skill.
  - **Resolution is not proxied; downloads are, host-only.** The plan's premise that crate_universe copies `~/.cargo/config.toml` is wrong (isolated `CARGO_HOME`, only its `cargo_config` attribute); `CARGO_BAZEL_ISOLATED=false` fails in cargo-bazel. Downloads go through `:3080` with a downloader `rewrite` + `block static.crates.io` in the uncommitted `user.bazelrc`, documented in the guide.
- **Exclusion detection is a heuristic** (grep for process spawning, workspace binaries, docker, git, sandboxes, excluded dev-dependencies). The implementer may move a listed test to `excluded` when it turns out to need any of those, writing it into the crate's TODO — never the other way without running it.

## Technical debt & production readiness

- Crate **resolution** (the splicing `cargo metadata`) reads the crates.io index directly, not through `:3080` — see *Decisions*. Not a TODO: it is one index read per resolution, and turning isolation off fails inside cargo-bazel.
- No other debt: no test excluded, no FIXME/TODO added in code.

## Refactoring needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation results

### Green (2026-12-22)

- `scripts/bazel-acceptance.sh bazel/acceptance/bootstrap.txt` → ✓ exit 0 with Bazel 9.3.3, `env -i`, nix-free `PATH`: 6 labels built (435 actions), 5/5 test targets PASSED — `tddy-fs-unit` 11 tests, `test-async_fs` 1, `test-atomic_write` 8, `test-conformance` 26, `test-direct_disk_io` 5 (the new symlink test included).
- `./test -p tddy-fs` (scoped) → all green, incl. the new `a_symlinked_source_file_is_scanned_like_the_file_it_names` (red first: `left: []`). `cargo clippy -p tddy-fs --all-targets -- -D warnings` clean (`./dev`), `cargo fmt -p tddy-fs` clean.
- **Proxy proof (downloads):** with `~/.config/bazel/crates-proxy.cfg` (`rewrite static\.crates\.io/crates/(.*) http://127.0.0.1:3080/api/v1/crates/$1` + `block static.crates.io`), `bazel fetch --force --repository_cache=<empty dir>` of all 32 crate repos tddy-fs needs → `All requested repos fetched successfully` (42 cache entries). Negative control, block only: `Configured URL rewriter blocked all URLs: [https://static.crates.io/crates/uuid/1.23.3/download]`. The proxy log (`~/.cache/crates-io-proxy/proxy.log`) records warnings only, never a successful fetch, so it cannot serve as the proof.
- **Proxy (resolution):** not proxied (isolated `CARGO_HOME`); `CARGO_BAZEL_ISOLATED=false` → `Failed to locate crate indexes / Failed to get crate index config`.

### /validate-changes

Run 2026-12-22 on `079753c469` + the macro fix below. **Snapshot mode: full (off).**

- **Stack gate:** stack root, base `master`; branch on the master tip (0 behind); `origin/master..HEAD` holds only this PR's commits — clean.
- **Boundary:** only `packages/tddy-fs/BUILD.bazel` among crate BUILD files; no CI/workflow/`ci-web-only.ts` change; `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, `.cargo/config.toml` untouched; no protoc; no `cargo-bazel-lock.json`. The two Rust edits (tddy-fs `testing.rs` + its test) are the Bazel-required change recorded under *Decisions*.
- **Build:** `cargo build -p tddy-fs` ✅; clippy `-D warnings` ✅; `./test -p tddy-fs` ✅; `scripts/bazel-acceptance.sh --all` ✅.
- **Risk summary:** Critical 0 · Warning 0 (one fixed) · Info 1.
  - *Fixed (warning):* `bazel/rust.bzl` filtered `compile_data` with list membership — quadratic in Starlark for packages with thousands of files; now a dict lookup (`_without`). `--all` re-ran fully cached: identical actions.
  - *Info:* `unit_test_skips` entries are not cross-checked against a TODO by the runner (only `excluded` test files are). Acceptable while no node uses it; a node that does names the skip in its crate TODO and its acceptance list comment.
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-22-bazel-rust-bootstrap-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [x] Validate changes (/validate-changes)
- [x] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
