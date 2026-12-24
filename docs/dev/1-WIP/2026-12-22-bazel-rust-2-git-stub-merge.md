# Changeset: Bazel for the Rust crates, streak 2 — merges, rebases and stashes in the stub git; no test runs real git

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — a 3-way content merge with git's conflict markers, rebase's stop-and-resume states and the stash stack; then removing the marker and turning the guard strict
**Snapshot mode:** full
**PR**: [#1325](https://github.com/uppin/tddy-coder/pull/1325) · **Branch**: `feature/bazel-rust-2/git-stub-merge` · **Title**: `feat(git-stub): merges, rebases and stashes in the stub git; no test runs real git (#bazel-rust-2 16/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-git-stub-merge-initial-discovery.md`](./2026-12-22-bazel-rust-2-git-stub-merge-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- No `docs/dev/todo/2026-12-22-bazel-tests-*` record names a merge-family test of a crate in this stack: the crates that merge (`tddy-worktree-service`, `tddy-work-queue`, `tddy-workflow-recipes`) move to Bazel in the `sibling-sources` stack, so their Bazel exclusions are reconciled by whichever lands second
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: none is claimed by an open PR.

## Affected packages

- [`tddy-git-stub`](../../../packages/tddy-git-stub/)
- [`tddy-testing-commons`](../../../packages/tddy-testing-commons/) — `host_git_until` removed, guard strict
- The crates whose tests carry `host_git_until("git-stub-merge")` (screen: `tddy-worktree-service`, `tddy-work-queue`, `tddy-workflow-recipes`)
- Bazel layer: `bazel/acceptance/git-stub-merge.txt`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-git-stub-merge.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-git-stub-merge.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

The last capability of `tddy-git-stub`: `merge` (fast-forward, `--no-ff`, `--ff-only`, a 3-way content merge writing git's conflict markers, `--abort`), `merge-base` beyond `--is-ancestor` where the merge needs it, `rebase` (`--onto`, stopping on a conflict, `--abort`/`--continue` in the forms the contract uses), `stash` (`push -u -m`, `list`, `apply`, `drop`, `pop`), and `cherry-pick`/`revert` only if a test or production call needs them. With it the stub covers everything the tests use: this node removes the last `host_git_until` markers, deletes the marker itself, and makes the guard strict — no test, cargo or Bazel, can reach real git.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-git-stub`: `merge`, `rebase`, `stash` (and `cherry-pick`/`revert` only on demand) in the forms the contract uses; conformance tests for each (a clean merge, a conflicting merge byte-checked against git's markers, a rebase that stops and is aborted, the stash stack)
- cargo and Bazel at once: every `host_git_until("git-stub-merge")` marker comes out, those tests' spawns move to `tddy_testing_commons::git_stub::command()`
- `tddy-testing-commons`: `host_git_until` deleted; the guard turns strict — no `Command::new("git")` in any test or `src` outside `tddy-git-exec`, and no `host_git_until` anywhere
- `bazel/acceptance/git-stub-merge.txt` (the stub's merge conformance targets)

## Boundaries

- No octopus merges, no merge strategies beyond the default recursive/ort behaviour the tests observe, no `rerere`, no interactive rebase
- No commands outside the inventory, even if cheap — the contract grows only when a test or a production call needs it
- No crate moves onto Bazel here; the merge-using crates' Bazel exclusions belong to the `sibling-sources` nodes that move them; no change to `flake.nix`, `./dev`; `Cargo.toml` only for dev-dependencies on `tddy-testing-commons`
- Production code is untouched: with `TDDY_GIT_BIN` unset it still runs `git`
- Never forces a test green: a test that fails on the stub is a stub bug fixed here, never re-marked — after this node there is nothing to mark it with

## Placement

**Streak:** `#bazel-rust-2` — n16 of 19
**Unit:** stack `git-seam` — position 7 of 7 (n3 · n4 · n8 · n11 · n13 · n15 · **n16**)
**Base:** `feature/bazel-rust-2/restructuring-tests` (n15)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** n13 — the stub's commands up to `diff`/`apply`/`merge-base` (a merge is built on them); above n15 only because a stack is a line (flattening — n15 and n16 could be greened in parallel)

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n13 (#1323)` git-stub-diff (`feature/bazel-rust-2/git-stub-diff`) | `diff`, `apply --3way`, `merge-base`, `rev-list` in the stub | the merge and rebase handlers reuse its tree diff and 3-way apply | change its output formats or its conformance fixtures — ask its owner |
| `n8 (#1320)` git-stub-local (`feature/bazel-rust-2/git-stub-local`) | `tddy-testing-commons::git_stub`, the marker, the guard, the `./test`/CI/Bazel switch | deletes the marker and tightens the guard it wrote | change how the stub is located or exported |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `merge`, `rebase`, `stash` dispatched to `todo!()` handlers (`// TODO(git-stub-merge): implement`), their conformance tests (golden fixtures recorded by `record-goldens.sh`)
- the guard's strict mode written as a failing test (it lists every remaining marker and direct spawn)
- `bazel/acceptance/git-stub-merge.txt`
- Red reason: the handlers are `todo!()` and the markers still exist

## Green wave

**Wave:** 5 of 7
**Greenable independently:** once n13 (#1323) is green: its merge is built on n13 (#1323)'s diff and apply
**Concurrent with:** n14 (#1314), n15 (#1324)
**Blocks:** none — it is the git stack's top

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

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-merge.txt` passes, without nix on `PATH`; `--all` still passes
- [ ] No `host_git_until` exists; the strict guard passes and its negative control fails as expected
- [ ] CI green: every cargo test on the stub
- [ ] Lessons recorded in the `migration-to-bazel` skill; `docs/dev/guides/testing.md` states that tests never run real git (at wrap)

## Technical changes

### State A

On n15's branch: the stub covers local repositories, local-path remotes, diffs, patches and ignore rules; tests needing `merge`, `rebase` or `stash` carry `host_git_until("git-stub-merge")`.

### State B

The stub covers the whole contract; `host_git_until` is gone; the guard is strict. Every test in cargo and Bazel runs the stub.

### Delta

Cargo: the tests marked `host_git_until("git-stub-merge")` at n8 (or re-marked by n11/n13) move to the stub here.

The predicted files are listed in the discovery companion, Exploration 10 ("Files of this node's capability"); the stub's refusal decides at green.

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto n15 (`/pr-stack-rebase`).
2. [ ] `merge`: fast-forward, `--no-ff`, `--ff-only`, 3-way content merge with git's conflict markers and `MERGE_HEAD`, `--abort`.
3. [ ] `rebase`: replaying commits `--onto`, stopping on a conflict, `--abort` / `--continue`, in the forms the contract uses.
4. [ ] `stash`: `push -u -m`, `list`, `apply <sha>`, `drop`, `pop`.
5. [ ] Conformance tests green against golden fixtures.
6. [ ] Remove every `host_git_until("git-stub-merge")` marker; move those tests' spawns to `git_stub::command()`; scoped `./test -p` for the changed crates.
7. [ ] Delete `host_git_until`; the guard strict; negative control (plant `Command::new("git")` in a test, see the guard name it, restore).
8. [ ] Push and read CI: every cargo test green on the stub.
9. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-merge.txt`, then `--all`.
10. [ ] Lessons into the skill; the guides list the stub's full contract and say tests never run real git.

## Testing plan

**Level:** the stub's conformance tests (cargo and Bazel) and the guard; then the whole suite on CI.
**Why this level:** the stub's behaviour is its output, byte-checked against real git's recorded output; "no test runs real git" is observable only as the strict guard plus the whole suite passing on the stub.
**Regression:** `--all` re-runs every earlier list; CI runs every cargo test on the stub.

## Acceptance tests

**Check:** `./test -p tddy-git-stub -p tddy-testing-commons`, `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-merge.txt` (exit 0), `scripts/bazel-acceptance.sh --all`, and the PR's CI run green.

**Red (pass 2, 2026-12-22):** cargo — `./dev cargo test -p tddy-git-stub --test merge_conformance`: FAILS with `not yet implemented: git Init` (#1320's local handlers), then this node's `todo!()` merge/rebase/stash handlers; its golden (conflict markers included) is recorded from real git. `./dev cargo test -p tddy-testing-commons --test host_git_marker_guard`: the strict guard `no_test_runs_the_host_git_and_no_marker_remains` FAILS listing **253 files** that still spawn git directly or carry a marker. Bazel — `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-merge.txt` exits 3: `test-merge_conformance` and `tddy-testing-commons:test-git_stub` (#1320's `todo!()` helper) FAIL. `cargo clippy -p tddy-git-stub -p tddy-testing-commons --all-targets -D warnings` is clean.

`bazel/acceptance/git-stub-merge.txt`:

```
# feat(git-stub): merges, rebases and stashes in the stub git; no test runs real git (#bazel-rust-2 16/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/git-stub-merge.txt
test  //packages/tddy-git-stub:test-merge_conformance
test  //packages/tddy-testing-commons:test-git_stub
```

### Excluded tests

Nothing is excluded, and nothing can be marked: the marker no longer exists.

Cargo (the node's own acceptance): `./test -p tddy-git-stub -p tddy-testing-commons` — `tests/merge_conformance.rs` replays `tests/scenarios/merges.txt` (a clean `merge --no-edit`, a conflicting merge with `diff`'s combined markers and stage `:1:`, `merge --abort`, a `rebase` that stops and `rebase --abort`, `stash push`/`list`/`pop`) against `tests/golden/merges.out`, recorded from real git; `host_git_marker_guard.rs` gains `no_test_runs_the_host_git_and_no_marker_remains`, the strict guard over every `tests/` and every `src/` outside `tddy-git-exec`. The guard file stays `excluded` under Bazel until the sibling sources of #1306 are in this stack's tree (#1320's TODO).

## Hand-off state (2026-12-24, agent transfer)

**Head:** the branch tip of `feature/bazel-rust-2/git-stub-merge` (PR #1325, DRAFT). The branch sits on #1323's `f70e3e67e` with #1324's two commits (`7ab42753e`, `ccf6acbb5` equivalents after rebase) replayed by this agent; when the #1324 agent pushes its own rebased tip, rebase `--onto` it with upstream = `ccf6acbb5`'s rebased equivalent currently in this branch. Never push #1324's branch from here.

**Done and verified locally (scoped, `./test`-equivalent under the captured nix env, `-j2`):** the merge family (`merge`, `merge-tree --write-tree`, `rebase`, `stash`) in `packages/tddy-git-stub/src/merges*` over one flat-tree three-way merge; the `merges` golden passes byte for byte and the whole `tddy-git-stub` suite is green; markers stripped and crates green: `tddy-subagent-worktree` (26), `tddy-session-worktree` (7), `tddy-workflow-recipes` (11), `tddy-work-queue` (11), `tddy-session-agents` (4), `tddy-worktree-service` targets `worktree_sync`/`worktree_key_gate` (3). Three extra stub behaviours the sweep needed are in: `push --force-with-lease`, checkout's remote DWIM, the index lock. Lesson 60 is written; the bazel guide and the marker TODO state the end state.

**Stripped but NOT locally verified:** cargo was halted on instruction ("do not run cargo (bazel-less), CI will run it anyway") mid-sweep. `tddy-daemon-rpc` (20 markers: conversation/base-freshness/planned-pr/query/work-item/work-queue targets compiled and partly ran — `conversation_worktree_sync` 5, `orchestrator_base_freshness` 3, `planned_pr_mutation` 9 passed; `query_branch_resolution`, `work_item_git_tools`, `work_queue_commit_flow_rpc`, the project-home rebase tests and `orchestrator_role_exec_tools` did not complete; its three earlier failures were the unbuilt-`tddy-tools` harness gap, since fixed in the helper by building `./test`'s binary list) and `tddy-session-lifecycle` (17: ff-only orchestrator/project-home/antigravity + ten cgroup-gated sandbox markers) rely on CI. Flaky is red: do not widen timeouts to make them pass.

**Open decision — 49 tests still carry `host_git_until("git-stub-merge")`:** reported to the orchestrator 2026-12-24, awaiting the reshape-or-remove call. Groups: hooks 12 (`tddy-daemon-rpc/tests/async_start_acceptance.rs` 5, `project_home_git_tools_acceptance.rs` 1, `tddy-session-lifecycle/tests/session_list_starts_acceptance.rs` 5, `session_start_deadline_acceptance.rs` 1 — `worktree add` must execute `post-checkout`); ssh transport 22 (`tddy-agent-launch` 14, `tddy-daemon/tests/session_agent_remote_acceptance.rs` 1, `tddy-session-lifecycle/tests/target_git_key_session_acceptance.rs` 1, `session_sync_livekit_acceptance.rs` 6 — clone/fetch over ssh against a real sshd); pack serving 13 (`tddy-worktree-service/tests/remote_git_livekit_acceptance.rs` 12, `remote_git_ssh_serve_acceptance.rs` 1 — daemon serves upload-pack/receive-pack); https 2 (`session_start_deadline_acceptance.rs` — never-finishing clone). A permanent `real_git()` exemption was implemented and then reverted on instruction; nothing of it is in the tree. Until the decision lands, step 7 (delete `host_git_until`, strict guard) is blocked: the guard test in `tddy-testing-commons/tests/host_git_marker_guard.rs` is still the red-phase strict version and will list these 49 files plus the helper.

**Also pending:** step 9 (Bazel acceptance on a Bazel host — none on this Linux arm64 host; `bazel/acceptance/git-stub-merge.txt` stands as pushed in the contract commits), `/validate-*` passes, `/pr-wrap` doc moves (archive + `docs/dev/changesets/` + `docs/ft/build/changelog/` entries, PRD delete), and marking the PR ready — the PR stays DRAFT until the 49 are settled. Disk: `/mnt/data` 145G free; the finished #1323 worktree's `target/` was removed (its branch is pushed).

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **Stub git, not host or hermetic git (operator decision, 2026-12-22, relayed by the orchestrator as `m-53cc8eb8`).** Tests run against `tddy-git-stub`, our own Rust binary implementing the git CLI contract our code and tests rely on, failing loudly on anything outside it, with no fallback to real git. The executable is overridable by `TDDY_GIT_BIN` at one resolution point (`tddy-git-exec`). The planning probe (two of `tddy-git`'s three excluded tests passed with host `/usr/bin/git` in the darwin sandbox) is kept as evidence in the discovery, not as the route.
- **Cut by capability**: resolution point (n3) → local repositories and worktrees, plus the cargo/CI/Bazel switch to the stub for every test (n8) → local-path remotes and the SSH exec fixture (n11) → diffs, patches, ignore rules, history queries (n13) → merges, rebases and stashes, and the end of real git in tests (n16). Each node re-enables exactly the tests its capability completes; the stub's refusal names the missing command, so the classification checks itself.
- **Operator answers (2026-12-22, relayed by the orchestrator):** **D1 — cargo too**: no test anywhere runs host git; cargo and Bazel tests both run `tddy-git-stub`, and production code still defaults to `git` when `TDDY_GIT_BIN` is unset. **D2** — the variable is `TDDY_GIT_BIN`. **D3** — two new workspace crates, `tddy-git-exec` and `tddy-git-stub`, no new external dependency (`sha1`, `hex` are already in `Cargo.lock`). Each stub node switches its tests in cargo and Bazel at once; until the last stub node (n16), a test whose git the stub does not cover yet stays on real git behind a marker naming the node that moves it. The conformance safeguard is the stub's golden outputs recorded from real git.
- **Implementation record (green, this node):** the merge family shares one flat-tree three-way merge (the apply node's `merge3` with named marker labels); conflict stages live in an index sidecar (`<index>.unmerged`, the intent-to-add precedent) because the stub's index holds stage 0 only; merge state uses git's own files (`MERGE_HEAD`/`MERGE_MSG`/`MERGE_MODE`, the `rebase-merge/` names git writes, `refs/stash` with a real reflog as the stack order). The sweep also grew three behaviours the marked tests needed: `push --force-with-lease[=<ref>:<expected>]`, checkout's remote DWIM (a local tracking branch), and the index lock (a held `index.lock` refuses index writes; a write holds it). The `merges` golden passes byte for byte; skill lesson 60.
- **49 marked tests are not stub gaps:** their subjects are behaviours the stub refuses by design — executing hooks (12), ssh transports (22), serving the pack protocol (13), an https clone (2). The operator's rule (D1) is that no test depends on the host git, so this node grants no exemption; the set is reported to the orchestrator for the reshape-or-remove decision and stays marked until it lands. The ten sandboxed-CLI markers whose TODO recorded only a cgroup-v2 environmental gate ("host git fails identically") are deleted: the gate is unchanged.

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-git-stub-merge-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (self-approved under the AFK mandate, orchestrator 2026-12-22)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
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
