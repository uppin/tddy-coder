# Changeset: Bazel for the Rust crates, streak 2 — run every test against a stub git — local repositories and worktrees

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — a new binary with its own object store, plus switching every cargo, CI and Bazel test to it and marking the ones a later capability covers; breadth and a CI-driven inventory, not deep logic
**Snapshot mode:** full
**PR**: [#1320](https://github.com/uppin/tddy-coder/pull/1320) · **Branch**: `feature/bazel-rust-2/git-stub-local` · **Title**: `feat(git-stub): run every test against a stub git — local repositories and worktrees (#bazel-rust-2 8/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-git-stub-local-initial-discovery.md`](./2026-12-22-bazel-rust-2-git-stub-local-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-git.md`](../todo/2026-12-22-bazel-tests-tddy-git.md) — 🔶 partly: this node closes (1 row); the record stays for the rest
- [`2026-12-22-bazel-tests-tddy-agent-backend.md`](../todo/2026-12-22-bazel-tests-tddy-agent-backend.md) — 🔶 partly: this node closes (2 rows); the record stays for the rest
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-git-stub`](../../../packages/tddy-git-stub/) (new)
- [`tddy-testing-commons`](../../../packages/tddy-testing-commons/) — `git_stub` module
- [`tddy-git`](../../../packages/tddy-git/), [`tddy-agent-backend`](../../../packages/tddy-agent-backend/) — Bazel re-enables
- Every crate with a test that needs a later capability — one `host_git_until` marker per test (the screen in the discovery, Exploration 10)
- `./test`, `.github/workflows/ci.yml` — build and export the stub
- Bazel layer: `bazel/rust.bzl`, `bazel/acceptance/git-stub-local.txt`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-git-stub-local.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-git-stub-local.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

`tddy-git-stub` is our own Rust binary implementing exactly the git CLI contract our code and tests use, over its own on-disk store, and failing loudly — exit 2, `tddy-git-stub: unsupported: git <argv>` — on any subcommand, flag, environment variable or URL outside it. It never runs real git. This first capability covers one repository and its worktrees: `init`, `config`, `add`, `commit`, `rev-parse`, `branch`, `checkout`, `switch`, `status`, `log`, `symbolic-ref`, `for-each-ref`, `update-ref`, `show-ref`, `show`, `cat-file`, `ls-files`, `ls-tree`, `write-tree`, `commit-tree`, `reset`, `clean`, `mv`, `rm`, `worktree add|list|remove|prune`.

From this node on **every test runs the stub, in cargo and in Bazel** (operator decision D1): `./test` builds `tddy-git-stub` first, as it does `tddy-tools`, and exports `TDDY_GIT_BIN`; CI ships the stub with the fixture binaries and exports it to the nextest legs; the Bazel macro gives every test target the stub (`git_stub` on by default). A test that needs a capability a later node adds is marked `tddy_testing_commons::git_stub::host_git_until("<node>")` — it stays on real git, with a TODO naming the node that removes the marker. Nothing else reaches real git. The three Bazel-excluded tests that need only this capability come back.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- new crate `packages/tddy-git-stub` (bin `tddy-git-stub`, lib for its own tests): argument parsing per subcommand with an explicit allow-list of flags; a `.git` directory (or `gitdir:` file for a worktree) holding `HEAD`, `refs/`, `config` and a content-addressed object store (`sha1` + `hex`, already in `Cargo.lock` — no new external dependency); output formats byte-identical to git's for every form the contract uses
- the refusal rule: anything outside the contract exits 2 naming the argv and pointing at the crate; the binary never spawns a process (a guard test)
- conformance tests over committed golden fixtures; `packages/tddy-git-stub/record-goldens.sh` re-records them from real git — a script a person runs when the contract grows, never a test
- `tddy-testing-commons::git_stub`: `program()` — `TDDY_GIT_BIN` when set, else `tddy-git-stub` through `tddy-workspace-bins`' profile-aware lookup, panicking with `cargo build -p tddy-git-stub` when it is missing (never `git` on `PATH`); `command()` — a `std::process::Command` on it; `host_git_until(node)` — the transitional marker: points `TDDY_GIT_BIN` at the host `git` for the current test and returns a guard that restores it
- `./test`: `-p tddy-git-stub` in the prebuilt list and `TDDY_GIT_BIN` exported for the run; CI: `tddy-git-stub` in the `Rust build` job's `rust-fixture-bins` artifact and `TDDY_GIT_BIN` exported to the nextest legs and the e2e archive run
- `bazel/rust.bzl`: `git_stub` (default `True`) → `//packages/tddy-git-stub:bin-tddy-git-stub` in every test target's `data` and `TDDY_GIT_BIN=$(rlocationpath …)` in `test_run_env`; `False` only on `tddy-git-stub`'s own targets
- the marking: every test that fails under the stub with a refusal for a later capability gets `host_git_until("git-stub-remotes" | "git-stub-diff" | "git-stub-merge")` plus `// TODO(#bazel-rust-2 <node>): moves to the stub`; a test whose git is all local moves its own spawns to `git_stub::command()`
- a guard test in `tddy-testing-commons`: a test source that spawns git directly (`Command::new("git")`) must carry a `host_git_until` marker; it names each offender
- `bazel/acceptance/git-stub-local.txt`; the three `excluded` lines; the TODO rows

## Boundaries

- No remotes (`remote`, `push`, `fetch`, `clone`, `ls-remote`) — n11; no `diff`, `apply`, `rev-list`, `merge-base`, `check-ignore`, `read-tree` — n13; no `merge`, `rebase`, `stash` — n16. Until then those exit 2, by design, and the tests needing them carry the marker
- Never falls back to real git, never shells out, never reads the user's global git config; the only way to real git is the explicit, TODO-carrying marker
- Does not change `tddy-git-exec` — n3 owns the resolution point; a gap is raised with n3
- Does not touch the SSH exec fixture (n11): tests that use it are marked for n11 when they fail
- No crate moves onto Bazel here except the new crate this node adds; no change to `flake.nix`, `./dev`; `Cargo.toml` / `Cargo.lock` only for the new crate and dev-dependencies on `tddy-testing-commons`
- Never forces a test green: a test that fails under the stub for a local command is this node's bug to fix, not to mark

## Placement

**Streak:** `#bazel-rust-2` — n8 of 19
**Unit:** stack `git-seam` — position 3 of 7 (n3 · n4 · **n8** · n11 · n13 · n15 · n16)
**Base:** `feature/bazel-rust-2/test-bins` (n4)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** in stack `git-seam` because n3 sits below it; above n4 only because `gh stack` needs a line (flattening — see Green wave)

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n3 (#1318)` git-seam (`feature/bazel-rust-2/git-seam`) | `tddy-git-exec`: `git_program()` / `git_command()` / `tokio_git_command()` reading `TDDY_GIT_BIN`, every source spawn site routed through it | `TDDY_GIT_BIN` honoured by every spawn site through `tddy_git_exec`; a relative `TDDY_GIT_BIN` (the macro passes a runfiles path) resolved once at first use | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- the crate `packages/tddy-git-stub` with its CLI skeleton: every local subcommand dispatched to a `todo!()` handler (`// TODO(git-stub-local): implement`), the refusal path implemented
- its conformance tests (golden fixtures) and the refusal tests — the refusal ones pass, the subcommand ones fail
- `tddy-testing-commons::git_stub` declared (`todo!()` bodies) with its tests (resolution through `TDDY_GIT_BIN`, through the workspace bin dir, a missing stub panics naming the build command, `git` on `PATH` is never used, the marker restores the variable) and the guard test
- `git_stub` in the macro, default on; the three files out of `excluded_tests`; `bazel/acceptance/git-stub-local.txt`
- Red reason: the stub's handlers and `git_stub`'s bodies are `todo!()`, so the re-enabled tests fail at their first git call and the guard lists every test source that spawns git directly
- `./test` and CI change at green, once the stub builds: exporting a `todo!()` stub would turn the whole CI run red

## Green wave

**Wave:** 2 of 7
**Greenable independently:** once n3 (#1318) is green: its tests use its mechanism
**Concurrent with:** n7 (#1310)
**Blocks:** n11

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

- [ ] The re-enabled tests pass under `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-local.txt`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes, with every test target on the stub
- [ ] `./test` and CI export `TDDY_GIT_BIN`; every cargo test passes on the stub or carries `host_git_until` naming n11, n13 or n16 — the PR's CI run is green
- [ ] The guard and its negative control pass; conformance tests green against the golden fixtures
- [ ] Every test still left out carries its real cause in its TODO; closed TODOs marked ✅ RESOLVED HERE
- [ ] Lessons recorded in the `migration-to-bazel` skill; `docs/dev/guides/testing.md` and `docs/dev/guides/bazel.md` describe the stub, the marker and how to re-record goldens (at wrap)

## Technical changes

### State A

On n4's branch: `tddy-git-exec` resolves `TDDY_GIT_BIN` at one point (n3), nothing sets it, and every test runs real git. Three tests of `tddy-git` and `tddy-agent-backend` are excluded under Bazel.

### State B

Every test, cargo and Bazel, runs `tddy-git-stub` unless it carries `host_git_until(<node>)`. `./test -p tddy-git-stub -p tddy-testing-commons` passes; `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-local.txt` passes (and `--all`); CI is green with the stub exported.

### Delta

| Crate | Tests re-enabled | Today excluded in | TODO |
|---|---|---|---|
| [`tddy-git`](../../../packages/tddy-git/) | 1: `branch_worktree_resolution.rs` | `bazel/acceptance/restructure-git.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md` |
| [`tddy-agent-backend`](../../../packages/tddy-agent-backend/) | 2: `headless_protocol_unit.rs`, `session_pointer.rs` | `bazel/acceptance/agent-backend.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md` |

Cargo: the screen (discovery, Exploration 10) predicts which of the 221 test files that spawn git end on the stub here and which get a marker for n11, n13 or n16:

| Capability (node) | Files, by their own git calls | Files, adding their crate's `src` git calls | Crates (crate-level count) |
|---|---|---|---|
| local (n8 git-stub-local) | 75 | 39 | `tddy-code-restructuring` 8, `tddy-daemon` 6, `tddy-index-daemon` 6, `tddy-agent-launch` 4, `tddy-daemon-livekit` 4, `tddy-agent-backend` 2, `tddy-coder` 2, `tddy-daemon-sandbox` 1, `tddy-livekit-compat-tests` 1, `tddy-presenter` 1, `tddy-session-activity` 1, `tddy-session-files` 1, `tddy-subagent-worktree` 1, `tddy-zed-extensions` 1 |
| remotes (n11 git-stub-remotes) | 124 | 32 | `tddy-daemon` 6, `tddy-git` 6, `tddy-telegram-control` 6, `tddy-integration-tests` 4, `tddy-coder` 2, `tddy-projects` 2, `tddy-spawn` 2, `tddy-agent-launch` 1, `tddy-coder-cli` 1, `tddy-e2e` 1, `tddy-git-clone` 1 |
| diff (n13 git-stub-diff) | 19 | 121 | `tddy-session-lifecycle` 58, `tddy-daemon-rpc` 39, `tddy-session-worktree` 12, `tddy-daemon-livekit` 2, `tddy-session-agents` 2, `tddy-session-sync` 2, `tddy-tool-engine` 2, `tddy-index-daemon` 1, `tddy-integration-tests` 1, `tddy-livekit-compat-tests` 1, `tddy-sandbox` 1 |
| merge (n16 git-stub-merge) | 3 | 29 | `tddy-worktree-service` 19, `tddy-workflow-recipes` 6, `tddy-work-queue` 4 |

The predicted files are listed in the discovery companion, Exploration 10 ("Files of this node's capability"); the stub's refusal decides at green.

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto n4 (`/pr-stack-rebase`); n3's seam must be green below it.
2. [ ] Store and plumbing first: object store, refs, `HEAD`, index; `init`, `config`, `add`, `commit`, `rev-parse`, `write-tree`, `commit-tree`, `cat-file`, `ls-tree`.
3. [ ] Branching: `branch`, `checkout`, `switch`, `symbolic-ref`, `for-each-ref`, `update-ref`, `show-ref`, `reset`, `clean`, `mv`, `rm`, `show`, `log`, `status --porcelain`, `ls-files`.
4. [ ] Worktrees: `worktree add|list --porcelain|remove --force|prune`, with the `gitdir:` file and the common-dir layout `rev-parse --git-common-dir` reports.
5. [ ] `record-goldens.sh`; every conformance test green against its golden fixture; the refusal tests name argv for an unknown subcommand, an unknown flag, an unsupported env var (`GIT_INDEX_FILE`) and a URL remote. Temp-path canonicalization (`/tmp` vs `/private/tmp`): the stub reports paths the way git does (`realpath`), checked by a conformance test.
6. [ ] `tddy-testing-commons::git_stub`: `program`, `command`, `host_git_until`; its tests green.
7. [ ] Bazel: `git_stub` default on; `--all` with every test target on the stub. A Bazel test that now fails on a refusal for a later capability gets the marker (same rule as step 9); the three re-enabled files pass; `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-local.txt`.
8. [ ] `./test` and CI: build and export the stub. Scoped local run: `./test -p tddy-git-stub -p tddy-testing-commons -p tddy-git -p tddy-agent-backend`.
9. [ ] The workspace inventory, on CI (operator rule: past green, CI verifies): push, `#forcebuild` once, `scripts/ci-status.sh --failures`. A failure whose message is `tddy-git-stub: unsupported: git <cmd>` gets `host_git_until` for `<cmd>`'s node (remote → `git-stub-remotes`, diff family → `git-stub-diff`, merge/rebase/stash → `git-stub-merge`) with its TODO; a failure on a local command is a stub bug fixed here. Repeat until CI is green. The screen predicts the split; record the real one in the discovery.
10. [ ] The guard passes; negative control: drop one marker, see the guard name that file, restore.
11. [ ] Remove the old `excluded` lines and TODO rows; lessons into the skill; the guides describe `git_stub`, the marker, the contract list and `record-goldens.sh`.

## Testing plan

**Level:** two. (1) Cargo: `tddy-git-stub`'s conformance and refusal tests and `tddy-testing-commons`' `git_stub` tests, run by `./test -p`. (2) Bazel: the re-enabled tests by `scripts/bazel-acceptance.sh`.
**Why this level:** the stub's behaviour is its output, checked byte for byte against real git's recorded output; the switch is observable only as the whole test suite passing on the stub, which is CI's run.
**Regression:** CI runs the whole workspace on the stub; `--all` re-runs every earlier Bazel list on it.

## Acceptance tests

**Check:** `./test -p tddy-git-stub -p tddy-testing-commons` (the conformance, refusal, `git_stub` and guard tests), `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-local.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`, and the PR's CI run green with `TDDY_GIT_BIN` exported.

**Red (pass 2, 2026-12-22):** cargo — `./dev cargo test -p tddy-git-stub --no-fail-fast`: 3 unit + 6 refusal tests pass (the refusal path is implemented); the 3 `local_conformance` scenarios FAIL with `not yet implemented: git Init` against goldens recorded from real git by `record-goldens.sh`. `./dev cargo test -p tddy-testing-commons --test git_stub --test host_git_marker_guard`: the 7 `git_stub` tests FAIL (`not yet implemented: git_stub::program` / `host_git_until`; the two `should_panic` ones because the message is not the build command); the guard's scan reads the workspace and the guard FAILS listing **191 test sources** that spawn git with no `host_git_until` marker. Bazel — `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-local.txt` exits 3: the stub builds, `tddy-git-stub-unit` and `test-refusal` pass, `test-local_conformance` and `tddy-testing-commons:test-git_stub` FAIL; the three re-enabled files (`branch_worktree_resolution`, `headless_protocol_unit`, `session_pointer`) PASS — on the host git, which their own `Command::new("git")` still reaches. `cargo clippy -p tddy-testing-commons -p tddy-git-stub --all-targets -D warnings` and `cargo fmt --all --check` are clean.

`bazel/acceptance/git-stub-local.txt`:

```
# feat(git-stub): run every test against a stub git — local repositories and worktrees (#bazel-rust-2 8/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/git-stub-local.txt
build //packages/tddy-git-stub:bin-tddy-git-stub
test  //packages/tddy-git-stub:tddy-git-stub-unit
test  //packages/tddy-git-stub:test-local_conformance
test  //packages/tddy-git-stub:test-refusal
test  //packages/tddy-testing-commons:test-git_stub
test  //packages/tddy-git:test-branch_worktree_resolution
test  //packages/tddy-agent-backend:test-headless_protocol_unit
test  //packages/tddy-agent-backend:test-session_pointer
excluded packages/tddy-testing-commons/tests/host_git_marker_guard.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-testing-commons.md
```

### Excluded tests

| Test | Why it is left out | TODO |
|---|---|---|
| `packages/tddy-testing-commons/tests/host_git_marker_guard.rs` | reads sibling packages: the guard scans every crate's `tests/`, which needs the `-cargo-files` filegroups of #bazel-rust-2 1/19 (sibling-sources, #1306) in the other stack — cargo runs it (pass 2) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-testing-commons.md` |

A test needing a later capability is not excluded but marked `host_git_until(<node>)`, in cargo and Bazel alike.

### Links revised in pass 2

- **`tddy-git-exec` must read `TDDY_GIT_BIN` on every call** (#1318, `git-seam`): `host_git_until` changes the variable for one test, and `./test` runs a test binary's tests in one process, so a value cached at first use would leak the marker (or the stub) into the next test. The start directory a relative value resolves against is still captured once. Recorded on #1318 as a third commit; no edge moves — this node already sits above it.
- **The three re-enabled files pass under Bazel already — on the host git.** They spawn `Command::new("git")` themselves, and `tddy-git` still spawns git directly (58 sites), so `TDDY_GIT_BIN` does not reach them yet. They are in this list for the state after green: moved to `git_stub::command()` (and production `tddy-git` onto `tddy-git-exec`, n3), they must still pass, now against the stub. The guard (cargo) is what fails for them today.

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **Stub git, not host or hermetic git (operator decision, 2026-12-22, relayed by the orchestrator as `m-53cc8eb8`).** Tests run against `tddy-git-stub`, our own Rust binary implementing the git CLI contract our code and tests rely on, failing loudly on anything outside it, with no fallback to real git. The executable is overridable by `TDDY_GIT_BIN` at one resolution point (`tddy-git-exec`). The planning probe (two of `tddy-git`'s three excluded tests passed with host `/usr/bin/git` in the darwin sandbox) is kept as evidence in the discovery, not as the route.
- **Cut by capability**: resolution point (n3) → local repositories and worktrees, plus the cargo/CI/Bazel switch to the stub for every test (n8) → local-path remotes and the SSH exec fixture (n11) → diffs, patches, ignore rules, history queries (n13) → merges, rebases and stashes, and the end of real git in tests (n16). Each node re-enables exactly the tests its capability completes; the stub's refusal names the missing command, so the classification checks itself.
- **Opt-out marker, not opt-in (recommended; the orchestrator's brief gave opt-in as an example).** From n8, `./test`, CI and the Bazel macro give **every** test the stub; a test that still needs real git calls `tddy_testing_commons::git_stub::host_git_until("<node>")` with a `TODO(#bazel-rust-2 <node>)`. An opt-in helper would leave every test it is not added to on real git, and a test that reaches git only through production code is invisible to a grep (the planning screen found 221 test files that spawn git themselves; how many more reach it indirectly is unknown). With the stub exported for every run, such a test fails loudly at n8 and gets marked, so the inventory is complete by construction. The marker returns a guard that restores `TDDY_GIT_BIN` when the test ends; that is sound because nextest (CI) runs each test in its own process and `./test` runs `--test-threads=1`. A bare multi-threaded `cargo test` of a binary that mixes marked and unmarked tests is not supported until n16 removes the marker.
- **Golden outputs come from a script, not a test.** `packages/tddy-git-stub/record-goldens.sh` runs real git once to (re)write the committed fixtures when the contract grows; no test runs it, so no test runs real git.
- **Known residual:** a bare `cargo test -p <crate>` outside `./test` leaves `TDDY_GIT_BIN` unset, so code under test runs the production default. `./test` and CI are the gates; a `.cargo/config.toml` `[env]` default was rejected because it would also point `cargo run` at the stub.
- **Operator answers (2026-12-22, relayed by the orchestrator):** **D1 — cargo too**: no test anywhere runs host git; cargo and Bazel tests both run `tddy-git-stub`, and production code still defaults to `git` when `TDDY_GIT_BIN` is unset. **D2** — the variable is `TDDY_GIT_BIN`. **D3** — two new workspace crates, `tddy-git-exec` and `tddy-git-stub`, no new external dependency (`sha1`, `hex` are already in `Cargo.lock`). Each stub node switches its tests in cargo and Bazel at once; until the last stub node (n16), a test whose git the stub does not cover yet stays on real git behind a marker naming the node that moves it. The conformance safeguard is the stub's golden outputs recorded from real git.
- **Tests of crates still off Bazel that need a binary or git** (supervisor, worktree-service, …) are excluded by the crate-move nodes and wait for this node's mechanism; they are re-enabled by whichever of the two lands second (their TODO says which node).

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-git-stub-local-initial-discovery.md`)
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
