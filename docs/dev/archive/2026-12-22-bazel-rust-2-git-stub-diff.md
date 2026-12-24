# Changeset: Bazel for the Rust crates, streak 2 — diffs, patches, ignore rules and history queries in the stub git

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — diff output formats, a 3-way patch apply and gitignore matching are the hardest parts of the contract
**Snapshot mode:** full
**PR**: [#1323](https://github.com/uppin/tddy-coder/pull/1323) · **Branch**: `feature/bazel-rust-2/git-stub-diff` · **Title**: `feat(git-stub): diffs, patches, ignore rules and history queries in the stub git (#bazel-rust-2 13/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-git-stub-diff-initial-discovery.md`](./2026-12-22-bazel-rust-2-git-stub-diff-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-session-worktree.md`](../todo/2026-12-22-bazel-tests-tddy-session-worktree.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-subagent-worktree.md`](../todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-sandbox.md`](../todo/2026-12-22-bazel-tests-tddy-sandbox.md) — 🔶 partly: this node closes (1 row); the record stays for the rest
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-git-stub`](../../../packages/tddy-git-stub/)
- [`tddy-session-worktree`](../../../packages/tddy-session-worktree/)
- [`tddy-subagent-worktree`](../../../packages/tddy-subagent-worktree/)
- [`tddy-sandbox`](../../../packages/tddy-sandbox/)
- Bazel layer: `bazel/acceptance/git-stub-diff.txt`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-git-stub-diff.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-git-stub-diff.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

The fourth capability of `tddy-git-stub`: `diff` (`--cached`, `--numstat`, `--name-status`, `--name-only`, `--binary`, `-z`, `--no-renames`), `apply` (`--3way`), `check-ignore --stdin -z` with `.gitignore` semantics and `GIT_CEILING_DIRECTORIES`, `rev-list` (`--count`, `--left-right`, `--first-parent`, `--no-walk`, `-n`), `merge-base` (`--is-ancestor`). The nine tests of the session/subagent worktree crates and `tddy-sandbox` that diff, pull ranges or match ignore rules come back.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-git-stub`: `diff`, `apply --3way`, `check-ignore`, `rev-list`, `merge-base` in the forms the contract uses; conformance tests for each (golden diffs, a 3-way conflict, ignore patterns with negation and directory rules)
- the re-enabled Bazel tests of `tddy-sandbox` (the macro gives them the stub by default since n8); their fixture helpers on `tddy_testing_commons::git_stub::command()`
- `bazel/acceptance/git-stub-diff.txt`; the nine `excluded` lines; the TODO rows
- `read-tree` (the index-based diffs of `tddy-session-agents` and `tddy-tool-engine`)
- cargo and Bazel at once: every `host_git_until("git-stub-diff")` marker comes out, and those tests' own git spawns move to `tddy_testing_commons::git_stub::command()`

## Boundaries

- No rename detection, no textconv or external diff (the contract passes `--no-renames`, `--no-textconv`, `--no-ext-diff`)
- No commands outside the inventory, even if cheap — the contract grows only when a test or a production call needs it
- No crate moves onto Bazel here; no change to `flake.nix`, `./dev`; `Cargo.toml` only for dev-dependencies on `tddy-testing-commons`
- No `merge`, `rebase`, `stash` — n16
- Never forces a test green: a file that fails for a cause this node does not own goes back to `excluded` with that cause

## Placement

**Streak:** `#bazel-rust-2` — n13 of 19
**Unit:** stack `git-seam` — position 5 of 7 (n3 · n4 · n8 · n11 · **n13** · n15 · n16)
**Base:** `feature/bazel-rust-2/git-stub-remotes` (n11)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** n11 — the stub's commands up to that capability, and the `git_stub` macro option

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n11 (#1321)` git-stub-remotes (`feature/bazel-rust-2/git-stub-remotes`) | local-path remotes in `tddy-git-stub` (`remote`, `push`, `fetch`, `clone`, `ls-remote`) | the stub's commands up to that capability, and the `git_stub` macro option | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- the new subcommands dispatched to `todo!()` handlers (`// TODO(git-stub-diff): implement`), their conformance tests
- the nine files out of `excluded_tests`, `bazel/acceptance/git-stub-diff.txt`
- Red reason: the handlers are `todo!()`; the tests fail at their first `diff`/`apply`/`check-ignore`

## Green wave

**Wave:** 4 of 7
**Greenable independently:** once n11 (#1321) is green: its tests use its mechanism
**Concurrent with:** n12 (#1313)
**Blocks:** n15, n16 (n16 is the last stub node; n15 re-enables the restructuring tests)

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

- [ ] The re-enabled tests pass under `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-diff.txt`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes
- [ ] Every test still left out carries its real cause in its TODO; closed TODOs marked ✅ RESOLVED HERE
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] No `host_git_until("git-stub-diff")` marker remains; CI green on the stub

## Technical changes

### State A

On `master` (or the predecessor in its stack), these crates are on Bazel with the tests below excluded or skipped and named in their TODOs.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/git-stub-diff.txt` passes (and `--all`): the tests run under Bazel unchanged; their `excluded` lines and TODO rows are gone.

### Delta

| Crate | Tests re-enabled | Today excluded in | TODO |
|---|---|---|---|
| [`tddy-session-worktree`](../../../packages/tddy-session-worktree/) | 3: `branch_base_sync_acceptance.rs`, `branch_worktree_intent_acceptance.rs`, `unified_chain_base_resolution.rs` | `bazel/acceptance/session-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-worktree.md` |
| [`tddy-subagent-worktree`](../../../packages/tddy-subagent-worktree/) | 5: `caller_sync_acceptance.rs`, `conversation_worktree_acceptance.rs`, `diff_acceptance.rs`, `range_pull_acceptance.rs`, `subagent_lineage_acceptance.rs` | `bazel/acceptance/process-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md` |
| [`tddy-sandbox`](../../../packages/tddy-sandbox/) | 1: `context_manifest_acceptance.rs` | `bazel/acceptance/process-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox.md` |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto n11 (`/pr-stack-rebase`).
2. [ ] `rev-list` and `merge-base` over the commit graph.
3. [ ] `diff` (tree↔tree, tree↔index, index↔worktree; numstat/name-status/name-only; `--binary`; `-z`), byte-checked against golden fixtures.
4. [ ] `apply` and `apply --3way` (conflict markers as git writes them).
5. [ ] `check-ignore --stdin -z` with `.gitignore` / `info/exclude` semantics and `GIT_CEILING_DIRECTORIES`; the `./` prefix echo the sandbox relies on.
6. [ ] Run the nine files; nothing may stay refused — a missing piece is added here or the test stays excluded with an explicit TODO naming the missing command.
7. [ ] Cargo: remove every `host_git_until("git-stub-diff")` marker and move those tests' spawns to `git_stub::command()`. A refusal for `merge`/`rebase`/`stash` re-marks the test for n16 (TODO updated). Scoped `./test -p` for the crates whose tests changed, then push and read CI.
8. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-diff.txt`, then `--all`.
9. [ ] Remove the old `excluded` lines and TODO rows; empty TODOs are ✅ RESOLVED HERE; lessons into the skill; the guide lists the contract so far.

Cargo: the tests marked `host_git_until("git-stub-diff")` at n8 move to the stub here.

The predicted files are listed in the discovery companion, Exploration 10 ("Files of this node's capability"); the stub's refusal decides at green.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI runs every cargo test on the stub, so a marker removed too early, or a stub change that breaks an earlier capability, turns it red.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-diff.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** cargo — `./dev cargo test -p tddy-git-stub --test diffs_conformance`: FAILS with `not yet implemented: git Init` (#1320's local handlers), then this node's `todo!()` diff handlers; its golden is recorded from real git. Bazel — `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-diff.txt` exits 3: `tddy-git-stub:test-diffs_conformance` FAILS; the eight re-enabled tests PASS on the host git; `branch_worktree_intent_acceptance` went back excluded (it fails to compile: `couldn't read …/tddy-service/proto/tddy/v1/remote.proto`). `cargo clippy -p tddy-git-stub --all-targets -D warnings` is clean.

`bazel/acceptance/git-stub-diff.txt`:

```
# feat(git-stub): diffs, patches, ignore rules and history queries in the stub git (#bazel-rust-2 13/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/git-stub-diff.txt
test  //packages/tddy-git-stub:test-diffs_conformance
test  //packages/tddy-session-worktree:test-branch_base_sync_acceptance
test  //packages/tddy-session-worktree:test-unified_chain_base_resolution
test  //packages/tddy-subagent-worktree:test-caller_sync_acceptance
test  //packages/tddy-subagent-worktree:test-conversation_worktree_acceptance
test  //packages/tddy-subagent-worktree:test-diff_acceptance
test  //packages/tddy-subagent-worktree:test-range_pull_acceptance
test  //packages/tddy-subagent-worktree:test-subagent_lineage_acceptance
test  //packages/tddy-sandbox:test-context_manifest_acceptance
excluded packages/tddy-session-worktree/tests/branch_worktree_intent_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-worktree.md
```

Cargo (the node's own acceptance): `./test -p tddy-git-stub` — `tests/diffs_conformance.rs` replays `tests/scenarios/diffs.txt` (`diff`, `--name-only`, `--stat`, `merge-base`, `rev-list --count`, `check-ignore`, `diff --binary --output`, `apply --check`, `apply`) against `tests/golden/diffs.out`, recorded from real git.

### Excluded tests

| Test | Why it is left out | TODO |
|---|---|---|
| `packages/tddy-session-worktree/tests/branch_worktree_intent_acceptance.rs` | reads sibling packages: `include_str!` of `tddy-service/proto/tddy/v1/remote.proto` fails to compile without the sibling sources of #bazel-rust-2 1/19 (sibling-sources, #1306), in the other stack — found in pass 2; its git use is this node's, so the row stays open for the proto alone | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-worktree.md` |

### Links revised in pass 2

- **Eight re-enabled tests pass under Bazel already — on the host git** (their crates spawn git directly until #1318, git-seam, is green), so the stub's own conformance test joins the list to carry this node's red. No edge moves.
- **One test goes back excluded** for a cause in the other stack (above). No edge is added: it would need #1306 in this stack; the TODO names it instead.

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-git-stub-diff-initial-discovery.md`)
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
