# Changeset: Bazel for the Rust crates, streak 2 — resolve the git executable at one point, overridable by TDDY_GIT_BIN

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 3 — one new std-only crate and a mechanical reroute of 176 spawn sites in 25 crates; the risk is breadth, not logic
**Snapshot mode:** full
**PR**: [#1318](https://github.com/uppin/tddy-coder/pull/1318) · **Branch**: `feature/bazel-rust-2/git-seam` · **Title**: `feat(git-exec): resolve the git executable at one point, overridable by TDDY_GIT_BIN (#bazel-rust-2 3/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-git-seam-initial-discovery.md`](./2026-12-22-bazel-rust-2-git-seam-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-git-exec`](../../../packages/tddy-git-exec/)
- [`tddy-git`](../../../packages/tddy-git/)
- [`tddy-worktree-service`](../../../packages/tddy-worktree-service/)
- [`tddy-work-queue`](../../../packages/tddy-work-queue/)
- [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/)
- [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/)
- [`tddy-agent-launch`](../../../packages/tddy-agent-launch/)
- [`tddy-session-worktree`](../../../packages/tddy-session-worktree/)
- [`tddy-workflow-recipes`](../../../packages/tddy-workflow-recipes/)
- [`tddy-tool-engine`](../../../packages/tddy-tool-engine/)
- [`tddy-session-sync`](../../../packages/tddy-session-sync/)
- [`tddy-session-agents`](../../../packages/tddy-session-agents/)
- [`tddy-zed-extensions`](../../../packages/tddy-zed-extensions/)
- [`tddy-testing-commons`](../../../packages/tddy-testing-commons/)
- [`tddy-subagent-worktree`](../../../packages/tddy-subagent-worktree/)
- [`tddy-spawn`](../../../packages/tddy-spawn/)
- [`tddy-session-split`](../../../packages/tddy-session-split/)
- [`tddy-session-files`](../../../packages/tddy-session-files/)
- [`tddy-session-activity`](../../../packages/tddy-session-activity/)
- [`tddy-sandbox`](../../../packages/tddy-sandbox/)
- [`tddy-projects`](../../../packages/tddy-projects/)
- [`tddy-presenter`](../../../packages/tddy-presenter/)
- [`tddy-e2e`](../../../packages/tddy-e2e/)
- [`tddy-daemon-sandbox`](../../../packages/tddy-daemon-sandbox/)
- [`tddy-code-restructuring`](../../../packages/tddy-code-restructuring/)
- [`tddy-agent-backend`](../../../packages/tddy-agent-backend/)
- Bazel layer: `bazel/acceptance/git-seam.txt`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-git-seam.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-git-seam.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Today 176 `Command::new("git")` sites in 61 source files across 25 crates spawn git, and nothing names the executable once. This node adds the leaf crate `tddy-git-exec`: `git_program()` reads `TDDY_GIT_BIN` — unset, it is `git` on `PATH` and production behaves as today; set, it must be an executable file or the call fails naming it, never falling back to `PATH`. `git_command()` (std) and `tokio_git_command()` (feature `tokio`) build on it, and every source spawn site goes through them. A guard test fails on any `Command::new("git")` outside the crate. This is the operator's decision of 2026-12-22: tests run against a stub git (n8, n11, n13), reached through this one switch.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- new crate `packages/tddy-git-exec` (std only; feature `tokio` for `tokio::process`): `git_program() -> Result<PathBuf, GitProgramError>`, `git_command() -> Result<std::process::Command, _>`, `tokio_git_command() -> Result<tokio::process::Command, _>`; the one place that reads `TDDY_GIT_BIN`
- its `BUILD.bazel` (it is std-only, so it goes on Bazel at once) and its cargo tests: unset → `git`; set to an executable → that path; set to a relative path → resolved once against the directory the process started in (Bazel passes runfiles-relative paths, and a test may change directory later); set to a missing or non-executable path → an error naming the variable and the path, no fallback
- every source spawn site in the 25 crates rerouted through it (`Cargo.toml` + one line per site); each crate's existing tests are the regression proof (cargo, CI)
- a guard test in `tddy-git-exec` that scans `packages/*/src` for `Command::new("git")` and fails naming each file outside the crate, with the lesson-13 negative control done once at green
- the `BUILD.bazel` deps of the crates already on Bazel that gain the dependency (`tddy-git`, `tddy-session-worktree`, `tddy-subagent-worktree`, `tddy-sandbox`, `tddy-agent-backend`, `tddy-testing-commons`, `tddy-code-restructuring`, `tddy-presenter`, …)
- `bazel/acceptance/git-seam.txt`

## Boundaries

- No stub, no test re-enabled under Bazel, no change to `./test` or CI: the stub and the switch of every test to it are n8's; on this branch `TDDY_GIT_BIN` is unset everywhere and everything still runs real git
- Remote git — the `git …` command strings `tddy-git`'s `remote_process` / `ssh_exec` send to another host — is not a local spawn and stays as it is
- Test files that spawn git for fixtures are not touched here: n8 makes every test run the stub, and each stub node moves the fixtures of the tests its capability covers
- No behaviour change with the variable unset: same program, same arguments, same environment
- No crate moves onto Bazel here except the new crate this node adds; no CI job; no change to `flake.nix`, `./test`, `./dev`; `Cargo.toml` / `Cargo.lock` only for the new crate and the dependencies on it
- Never forces a test green: a file that fails for a cause this node does not own goes back to `excluded` with that cause

## Placement

**Streak:** `#bazel-rust-2` — n3 of 19
**Unit:** stack `git-seam` — position 1 of 7 (**n3** · n4 · n8 · n11 · n13 · n15 · n16)
**Base:** `master` (stack root)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** root of stack `git-seam`; n8 depend on it

## Dependencies

None: this node depends on no other node of the streak, and is based on `master`.

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- the crate `packages/tddy-git-exec` with its public functions declared (`todo!()` bodies marked `// TODO(git-seam): implement`) and its `BUILD.bazel`
- its cargo tests for the three resolution cases and the guard test
- `bazel/acceptance/git-seam.txt`: `build //packages/tddy-git-exec:tddy-git-exec`, `test //packages/tddy-git-exec:test-git_program_resolution`; the guard `excluded` under Bazel with `docs/dev/todo/2026-12-22-bazel-tests-tddy-git-exec.md` (pass 2: it reads every crate's sources, n1's capability in the other stack — no new edge, the TODO names #1306)
- Red reason: the bodies are `todo!()` and the guard lists the 61 files that still spawn git directly

## Green wave

**Wave:** 1 of 7
**Greenable independently:** yes — its tests need only `master` plus its own changes
**Concurrent with:** n1 (#1306), n2 (#1307), n4, n5 (#1308), n6 (#1309)
**Blocks:** n8

The streak's dependency edges (`⇐` behaviour need, `←` surface only):

    n1 sibling-sources: —
    n2 codegen: ← n1 (surface)
    n3 git-seam: —
    n4 test-bins: —
    n5 process-tests: —
    n6 serde-order: —
    n7 service-clients: ⇐ n2  ← n1 (surface)
    n8 git-stub-local: ⇐ n3
    n9 daemon-kernel: ⇐ n7  ← n1 (surface)
    n10 workflow-recipes: ⇐ n7  ← n1, n2 (surface)
    n11 git-stub-remotes: ⇐ n8
    n12 sandbox-runner: ⇐ n9  ← n1 (surface)
    n13 git-stub-diff: ⇐ n11
    n14 vm-libs: ⇐ n12, n9, n2  ← n1 (surface)
    n15 restructuring-tests: ⇐ n4, n13
    n16 git-stub-merge: ⇐ n13  ← n8 (surface)
    n17 session-crates: ⇐ n14, n10, n12  ← n1 (surface)
    n18 agent-launch: ⇐ n17  ← n1 (surface)
    n19 zed-cmake: ⇐ n17, n12, n9, n2  ← n1 (surface)

Stacks: `sibling-sources` n1 · n2 · n7 · n9 · n10 · n12 · n14 · n17 · n18 · n19 — waves 1 1 2 3 3 4 5 6 7 7; `git-seam` n3 · n4 · n8 · n11 · n13 · n15 · n16 — waves 1 1 2 3 4 5 5; standalone n5, n6. Streak order = the waves concatenated, blockers first (transitive dependents in brackets) — wave 1: n1 (9), n2 (8), n3 (5), n4 (1), n5 (0), n6 (0); wave 2: n7 (7), n8 (4); wave 3: n9 (5), n10 (3), n11 (3, after n10: its earliest dependency is later); wave 4: n12 (4), n13 (2); wave 5: n14 (3), n15 (0), n16 (0, after n15 for the same reason); wave 6: n17 (2); wave 7: n18 (0), n19 (0). The zed node is last, as the brief asked; the git stack ends on its last stub node, after which no test runs real git.
Flattening: n4 above n3, n8 above n4, n10 above n9, n12 above n10, n16 above n15, n19 above n18 only because a stack is a line — each pair could be greened in parallel.

## Scope

- [ ] The re-enabled tests pass under `scripts/bazel-acceptance.sh bazel/acceptance/git-seam.txt`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes
- [ ] Every test still left out carries its real cause in its TODO; closed TODOs marked ✅ RESOLVED HERE
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `master` (or the predecessor in its stack), these crates are on Bazel with the tests below excluded or skipped and named in their TODOs.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/git-seam.txt` passes (and `--all`): the tests run under Bazel unchanged; their `excluded` lines and TODO rows are gone.

### Delta

| Crate | Tests re-enabled | Today excluded in | TODO |
|---|---|---|---|

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `master`; `./test -p tddy-git-exec` shows the three resolution tests and the guard failing.
2. [ ] Implement `git_program`, `git_command`, `tokio_git_command`; the resolution tests pass.
3. [ ] Reroute the spawn sites crate by crate, dependencies first (`tddy-testing-commons`, `tddy-git`, then the rest); after each crate `cargo check -p <crate> --all-targets` (memory: `cargo build -p` misses test targets). Use `tddy-tools restructure` where it fits; hand edits are one line per site.
4. [ ] The guard passes; negative control: plant `Command::new("git")` in one crate's `src`, see the guard name it, restore.
5. [ ] Add `//packages/tddy-git-exec` to the `deps` of every crate already on Bazel that now depends on it; `scripts/bazel-acceptance.sh --all` stays green (host git, variable unset).
6. [ ] `./test -p` for the crates already on Bazel that changed (scoped); push and read CI for the rest — CI is the proof the 25 crates still pass with real git.
7. [ ] Cross-unit note for crate-move nodes: whichever lands second adds `//packages/tddy-git-exec` to the moved crate's `deps` (it comes from `Cargo.toml`, so a node that greens after this one picks it up by itself).
8. [ ] `docs/dev/guides/bazel.md` and the package docs: `TDDY_GIT_BIN`, at wrap. Lessons into the skill.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/git-seam.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** cargo — `./dev cargo test -p tddy-git-exec`: `git_program_resolution` 1 passed (the error message), 7 FAILED with `not yet implemented: resolve_git_program` / `git_program`; `single_resolution_point`: the scan reads the workspace (passes), and `no_crate_but_this_one_spawns_git_directly` FAILS listing **61 files** that spawn git with `Command::new("git")`. Bazel — `scripts/bazel-acceptance.sh bazel/acceptance/git-seam.txt` exits 3: the library builds, `test-git_program_resolution` FAILS. Build, `cargo fmt` and `cargo clippy -p tddy-git-exec --all-targets --all-features -D warnings` are clean on the surface.

`bazel/acceptance/git-seam.txt`:

```
# feat(git-exec): resolve the git executable at one point, overridable by TDDY_GIT_BIN (#bazel-rust-2 3/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/git-seam.txt
build //packages/tddy-git-exec:tddy-git-exec
test  //packages/tddy-git-exec:test-git_program_resolution
excluded packages/tddy-git-exec/tests/single_resolution_point.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-git-exec.md
```

Cargo (the node's own acceptance): `./test -p tddy-git-exec` — `tests/git_program_resolution.rs` (eight resolution cases) and `tests/single_resolution_point.rs` (the guard, which lists every `packages/*/src` file that still has `Command::new("git")`).

### Excluded tests

| Test | Why it is left out | TODO |
|---|---|---|
| `packages/tddy-git-exec/tests/single_resolution_point.rs` | reads sibling packages: it scans every crate's `src`, which needs the `-cargo-files` filegroups of #bazel-rust-2 1/19 (sibling-sources, #1306) in the other stack — cargo runs it | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git-exec.md` |

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **Stub git, not host or hermetic git (operator decision, 2026-12-22, relayed by the orchestrator as `m-53cc8eb8`).** Tests run against `tddy-git-stub`, our own Rust binary implementing the git CLI contract our code and tests rely on, failing loudly on anything outside it, with no fallback to real git. The executable is overridable by `TDDY_GIT_BIN` at one resolution point (`tddy-git-exec`). The planning probe (two of `tddy-git`'s three excluded tests passed with host `/usr/bin/git` in the darwin sandbox) is kept as evidence in the discovery, not as the route.
- **Cut by capability**: resolution point (n3) → local repositories and worktrees, plus the cargo/CI/Bazel switch to the stub for every test (n8) → local-path remotes and the SSH exec fixture (n11) → diffs, patches, ignore rules, history queries (n13) → merges, rebases and stashes, and the end of real git in tests (n16). Each node re-enables exactly the tests its capability completes; the stub's refusal names the missing command, so the classification checks itself.
- **Operator answers (2026-12-22, relayed by the orchestrator):** **D1 — cargo too**: no test anywhere runs host git; cargo and Bazel tests both run `tddy-git-stub`, and production code still defaults to `git` when `TDDY_GIT_BIN` is unset. **D2** — the variable is `TDDY_GIT_BIN`. **D3** — two new workspace crates, `tddy-git-exec` and `tddy-git-stub`, no new external dependency (`sha1`, `hex` are already in `Cargo.lock`). Each stub node switches its tests in cargo and Bazel at once; until the last stub node (n16), a test whose git the stub does not cover yet stays on real git behind a marker naming the node that moves it. The conformance safeguard is the stub's golden outputs recorded from real git.

## Technical debt & production readiness

_Populated during development._

## Refactoring needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-git-seam-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (self-approved under the AFK mandate, orchestrator 2026-12-22)
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' Bazel lists and cargo tests (`./test -p {package}` where Rust changed) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt` where Rust changed)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

### Pass 2 revision (from #1320, git-stub-local)

`git_program()` reads `TDDY_GIT_BIN` on **every call**; only the start directory a relative value resolves
against is captured once. `host_git_until` (#1320) changes the variable for one test, and `./test` runs a test
binary's tests in one process, so a value cached at first use would leak into the next test. The surface is
unchanged; `/green` implements it this way.
