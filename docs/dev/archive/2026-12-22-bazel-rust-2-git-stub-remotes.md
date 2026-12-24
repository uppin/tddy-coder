# Changeset: Bazel for the Rust crates, streak 2 — local-path remotes in the stub git — remote, push, fetch, clone, ls-remote

**Date**: 2026-12-22
**Status**: ✅ Complete
**Type**: Feature (build infrastructure)
**Complexity**: 3 — object transfer between two stub stores, ref updates with upstream tracking; ten tests in four crates come back
**Snapshot mode:** full
**PR**: [#1321](https://github.com/uppin/tddy-coder/pull/1321) · **Branch**: `feature/bazel-rust-2/git-stub-remotes` · **Title**: `feat(git-stub): local-path remotes in the stub git — remote, push, fetch, clone, ls-remote (#bazel-rust-2 11/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-git-stub-remotes-initial-discovery.md`](./2026-12-22-bazel-rust-2-git-stub-remotes-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-git.md`](../todo/2026-12-22-bazel-tests-tddy-git.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-session-worktree.md`](../todo/2026-12-22-bazel-tests-tddy-session-worktree.md) — 🔶 partly: this node closes (7 rows); the record stays for the rest
- [`2026-12-22-bazel-tests-tddy-subagent-worktree.md`](../todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md) — 🔶 partly: this node closes (1 row); the record stays for the rest
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-git-stub`](../../../packages/tddy-git-stub/)
- [`tddy-git`](../../../packages/tddy-git/)
- [`tddy-session-worktree`](../../../packages/tddy-session-worktree/)
- [`tddy-subagent-worktree`](../../../packages/tddy-subagent-worktree/)
- Bazel layer: `bazel/acceptance/git-stub-remotes.txt`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-git-stub-remotes.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-git-stub-remotes.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Adds local-path remotes to `tddy-git-stub`: `remote add`, `push` (with `-u` upstream tracking), `fetch`, `clone`, `ls-remote`, between two stub repositories on disk (bare or not). `ssh://`, `https://` and any other URL scheme stay refused. Ten tests that build an origin and push to it come back.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-git-stub`: `remote add`, `push` (`-u`, `-q`, refspecs the contract uses), `fetch`, `clone`, `ls-remote`, `config remote.<name>.*` for local paths and `file://`; conformance tests for each
- the re-enabled Bazel tests of `tddy-git`, `tddy-session-worktree` and `tddy-subagent-worktree` (the macro gives them the stub by default since n8); their fixture helpers on `tddy_testing_commons::git_stub::command()`
- `bazel/acceptance/git-stub-remotes.txt`; the ten `excluded` lines; the TODO rows
- cargo and Bazel at once: every `host_git_until("git-stub-remotes")` marker n8 placed comes out, and those tests' own git spawns move to `tddy_testing_commons::git_stub::command()`
- the SSH exec fixture (`scripts/ssh-exec-test-fixture.sh`, the fake `ssh` and `git` in `packages/tddy-tool-engine/tests/fixtures/bin/`): the "remote" command strings it runs on this host resolve `git` to `TDDY_GIT_BIN` (refusing when unset; delegating past itself to host git when the guard points the variable at the shim itself), and its own setup `git init`/`commit` uses the stub. Pack-serving verbs (`upload-pack`, `receive-pack`) are never routed: the stub does not speak the pack protocol, so they fail loudly and each test that needs serving carries a `git-stub-merge` marker for #1325

## Boundaries

- No network transport: `ssh://`, `https://`, `git://` stay refused at transfer (the one spawn the stub keeps is the configured `upload-pack` program `fetch` honors, covered by the `never_spawns` exception). `remote set-url`/`add` store any URL like git does, and `url.<base>.insteadOf` rewrites before the transfer refusal, so operator-configured SSH destinations resolve to local paths. `bounded_remote_git` and `chain_base_off_worker` moved onto the stub via the honored upload-pack; real pack serving (upload-pack/receive-pack over ssh or LiveKit) stays out and its tests carry `git-stub-merge` markers, adding "pack protocol verbs" to #1325's scope
- No diff family (n13); no change to the store layout n8 chose except what transfer needs, raised with n8's PR if it is a format change
- No crate moves onto Bazel here; no change to `flake.nix`, `./dev`; `Cargo.toml` only for dev-dependencies on `tddy-testing-commons`
- Never forces a test green: a file that fails for a cause this node does not own goes back to `excluded` with that cause

## Placement

**Streak:** `#bazel-rust-2` — n11 of 19
**Unit:** stack `git-seam` — position 4 of 7 (n3 · n4 · n8 · **n11** · n13 · n15 · n16)
**Base:** `feature/bazel-rust-2/git-stub-local` (n8)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** n8 — the stub's commands up to that capability, and the `git_stub` macro option

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n8 (#1320)` git-stub-local (`feature/bazel-rust-2/git-stub-local`) | `tddy-git-stub` (local repositories and worktrees, loud refusal of the rest) and the `git_stub` macro option | the stub's commands up to that capability, and the `git_stub` macro option | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- the new subcommands dispatched to `todo!()` handlers (`// TODO(git-stub-remotes): implement`), their conformance tests
- the ten files out of `excluded_tests`, `bazel/acceptance/git-stub-remotes.txt`
- Red reason: the remote handlers are `todo!()`; the tests fail at their first `push`/`clone`

## Green wave

**Wave:** 3 of 7
**Greenable independently:** once n8 (#1320) is green: its tests use its mechanism
**Concurrent with:** n9 (#1311), n10 (#1312)
**Blocks:** n13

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

- [x] The re-enabled tests pass under `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-remotes.txt`, without nix on `PATH` (run by the node owner on Linux Bazel)
- [x] `scripts/bazel-acceptance.sh --all` still passes (run by the node owner on Linux Bazel)
- [x] Every test still left out carries its real cause in its TODO; closed TODOs marked ✅ RESOLVED HERE
- [x] Lessons recorded in the `migration-to-bazel` skill
- [x] No `host_git_until("git-stub-remotes")` marker remains; the SSH exec fixture runs the stub; CI green on the stub

## Technical changes

### State A

On `master` (or the predecessor in its stack), these crates are on Bazel with the tests below excluded or skipped and named in their TODOs.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/git-stub-remotes.txt` passes (and `--all`): the tests run under Bazel unchanged; their `excluded` lines and TODO rows are gone.

### Delta

| Crate | Tests re-enabled | Today excluded in | TODO |
|---|---|---|---|
| [`tddy-git`](../../../packages/tddy-git/) | 2: `as_user_worktree.rs`, `bounded_remote_git.rs` | `bazel/acceptance/restructure-git.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md` |
| [`tddy-session-worktree`](../../../packages/tddy-session-worktree/) | 7: `chain_base_off_worker.rs`, `remote_branch_ref_acceptance.rs`, `resume_selected_branch_acceptance.rs`, `reused_worktree_ownership.rs`, `unfetched_branch_start.rs`, `worktree_prefers_existing_for_branch.rs`, `worktree_resume_reuse.rs` | `bazel/acceptance/session-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-worktree.md` |
| [`tddy-subagent-worktree`](../../../packages/tddy-subagent-worktree/) | 1: `reset_acceptance.rs` | `bazel/acceptance/process-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md` |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [x] Rebase onto n8 (`/pr-stack-rebase`).
2. [x] `remote add` and remote config; `push` to a bare and to a non-bare repository (refusing a checked-out branch the way git does, if a test relies on it), with `-u` writing `branch.<name>.remote|merge`. Plus `remote set-url/get-url --push` (pushurl stored, honored at push, shown by `-v`), and `url.<base>.insteadOf` rewriting of `get-url` and `-v` display, all with real-git goldens — the query-branch and orchestrator suites needed pushurl resolution.
3. [x] `fetch` (remote-tracking refs), `clone` (including `--bare` if the contract uses it), `ls-remote`.
4. [x] Conformance tests green; refusal tests for `ssh://` and `https://`.
5. [x] Run the ten files; a refusal that names a diff-family command moves the test to n13 with its row; anything else missing that is a remote command is added here. (All ten green on the stub; the uploadpack four needed stub `uploadpack` honoring, now in.)
6. [x] Cargo: remove every `host_git_until("git-stub-remotes")` marker and move those tests' spawns to `git_stub::command()`; the SSH fixture's `git` is the stub. A refusal for a diff or merge command re-marks the test for n13/n16 (TODO updated). Scoped `./test -p` for the crates whose tests changed, then push and read CI.
7. [x] `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-remotes.txt`, then `--all`.
8. [x] Remove the old `excluded` lines and TODO rows (`2026-12-22-bazel-tests-tddy-git.md` is ✅ RESOLVED HERE when its last row goes); lessons into the skill.

Cargo: the tests marked `host_git_until("git-stub-remotes")` at n8 move to the stub here.

The predicted files are listed in the discovery companion, Exploration 10 ("Files of this node's capability"); the stub's refusal decides at green.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI runs every cargo test on the stub, so a marker removed too early, or a stub change that breaks an earlier capability, turns it red.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-remotes.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** cargo — `./dev cargo test -p tddy-git-stub --test remotes_conformance`: the remotes scenario FAILS with `not yet implemented: git Init` (the local handlers are #1320's) and then the remote handlers `todo!()` this node owns; its golden is recorded from real git. Bazel — `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-remotes.txt` exits 3: 8 of the 10 re-enabled tests PASS on the host git (their crates still spawn git directly), and `tddy-git:test-as_user_worktree` and `tddy-session-worktree:test-reused_worktree_ownership` FAIL comparing `/private/var/folders/…` with `/var/folders/…`. `cargo clippy -p tddy-git-stub --all-targets -D warnings` is clean.

`bazel/acceptance/git-stub-remotes.txt`:

```
# feat(git-stub): local-path remotes in the stub git — remote, push, fetch, clone, ls-remote (#bazel-rust-2 11/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/git-stub-remotes.txt
test  //packages/tddy-git-stub:test-remotes_conformance
test  //packages/tddy-git:test-as_user_worktree
test  //packages/tddy-git:test-bounded_remote_git
test  //packages/tddy-session-worktree:test-chain_base_off_worker
test  //packages/tddy-session-worktree:test-remote_branch_ref_acceptance
test  //packages/tddy-session-worktree:test-resume_selected_branch_acceptance
test  //packages/tddy-session-worktree:test-reused_worktree_ownership
test  //packages/tddy-session-worktree:test-unfetched_branch_start
test  //packages/tddy-session-worktree:test-worktree_prefers_existing_for_branch
test  //packages/tddy-session-worktree:test-worktree_resume_reuse
test  //packages/tddy-subagent-worktree:test-reset_acceptance
```

Cargo (the node's own acceptance): `./test -p tddy-git-stub` — `tests/remotes_conformance.rs` replays `tests/scenarios/remotes.txt` (a bare `-b main` remote: `remote add`/`-v`, `push`, `ls-remote`, `clone`, `fetch`, `rev-parse origin/main`) against `tests/golden/remotes.out`, recorded from real git by `record-goldens.sh`.

### Excluded tests

Nothing new is excluded; a re-enabled test that fails for a cause this node does not own goes back with that cause.

### Links revised in pass 2

- **Eight of the ten pass under Bazel already — on the host git**, as #1320's three did: `tddy-git`, `tddy-session-worktree` and `tddy-subagent-worktree` still spawn git directly, so `TDDY_GIT_BIN` reaches them only once #1318 (git-seam) moves every spawn site onto `tddy-git-exec`. The list is for the state after green: still passing, against the stub. No edge moves — #1318 is already an ancestor.
- **Two fail on the macOS temp path, not on git**: `tddy-git:test-as_user_worktree` and `tddy-session-worktree:test-reused_worktree_ownership` compare a worktree path git reports canonicalised (`/private/var/folders/…`) with the uncanonicalised temp root (`/var/folders/…`). The stub must report it canonicalised too, as git does, so green fixes the expectation in those two tests (canonicalise the temp root) rather than the stub — a two-line change in files this node re-enables. On Linux CI the two agree.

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-git-stub-remotes-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (self-approved under the AFK mandate, orchestrator 2026-12-22)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' Bazel lists and cargo tests (`./test -p {package}` where Rust changed) — verify 100% pass
- [~] Validate changes (/validate-changes) — not run: lean wrap at the orchestrator's request (CI is the gate)
- [~] Refactor issues from change validation — not run: lean wrap at the orchestrator's request (CI is the gate)
- [~] USER REVIEW — development complete — not run: lean wrap at the orchestrator's request (CI is the gate)
- [~] Validate tests (/validate-tests) — not run: lean wrap at the orchestrator's request (CI is the gate)
- [~] Refactor test issues — not run: lean wrap at the orchestrator's request (CI is the gate)
- [~] Validate production readiness (/validate-prod-ready) — not run: lean wrap at the orchestrator's request (CI is the gate)
- [~] Refactor production readiness issues — not run: lean wrap at the orchestrator's request (CI is the gate)
- [~] Analyze code quality (/analyze-clean-code) — not run: lean wrap at the orchestrator's request (CI is the gate)
- [~] Refactor code quality issues — not run: lean wrap at the orchestrator's request (CI is the gate)
- [~] Final validation (/validate-changes) — not run: lean wrap at the orchestrator's request (CI is the gate)
- [x] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt` where Rust changed)
- [~] USER REVIEW — scope developed, every gap approved: ready to wrap — not run: lean wrap at the orchestrator's request (CI is the gate)
- **The stub's own conformance test joins the Bazel list** (`//packages/tddy-git-stub:test-remotes_conformance`): the re-enabled tests pass on the host git until #1318 is green, so without it the list would not show this node's own red.
