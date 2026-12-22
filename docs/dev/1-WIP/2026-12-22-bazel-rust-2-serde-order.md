# Changeset: Bazel for the Rust crates, streak 2 — compare the rendered cursor slot as JSON values, not key order

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 1 — one in-crate test, one crate, unit level
**Snapshot mode:** full
**PR**: [#1309](https://github.com/uppin/tddy-coder/pull/1309) · **Branch**: `feature/bazel-rust-2/serde-order` · **Title**: `test(coding-agent-specs): compare the rendered cursor slot as JSON values, not key order (#bazel-rust-2 6/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-serde-order-initial-discovery.md`](./2026-12-22-bazel-rust-2-serde-order-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-coding-agent-specs.md`](../todo/2026-12-22-bazel-tests-tddy-coding-agent-specs.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-coding-agent-specs`](../../../packages/tddy-coding-agent-specs/)
- Bazel layer: `bazel/acceptance/serde-order.txt`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-serde-order.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-serde-order.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

`slots::cursor::tests::a_server_without_env_is_registered_without_an_env_block` compares rendered JSON text with sorted keys; under Bazel crate_universe unifies `serde_json/preserve_order` on (lesson 30), the keys come out in insertion order and the test fails. Comparing parsed `serde_json::Value`s makes it pass under both, and its `unit_test_skips` entry goes.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-coding-agent-specs/src/slots/cursor.rs`: that one test compares parsed values
- `packages/tddy-coding-agent-specs/BUILD.bazel`: its `unit_test_skips` entry removed
- `bazel/acceptance/serde-order.txt` (the `-unit` target)

## Boundaries

- No change to production rendering, and no feature change in `Cargo.toml`
- No crate moves onto Bazel here; no CI job; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`
- Never forces a test green: a file that fails for a cause this node does not own goes back to `excluded` with that cause

## Placement

**Streak:** `#bazel-rust-2` — n6 of 19
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it

## Dependencies

None: this node depends on no other node of the streak, and is based on `master`.

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/serde-order.txt` naming `//packages/tddy-coding-agent-specs:tddy-coding-agent-specs-unit`
- the `unit_test_skips` entry removed from the BUILD file
- Red reason: the test runs under Bazel and fails with the two JSON strings differing only in key order

## Green wave

**Wave:** 1 of 7
**Greenable independently:** yes — its tests need only `master` plus its own changes
**Concurrent with:** n1 (#1306), n2 (#1307), n3, n4, n5 (#1308)
**Blocks:** none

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

- [ ] The re-enabled tests pass under `scripts/bazel-acceptance.sh bazel/acceptance/serde-order.txt`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes
- [ ] Every test still left out carries its real cause in its TODO; closed TODOs marked ✅ RESOLVED HERE
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `master` (or the predecessor in its stack), these crates are on Bazel with the tests below excluded or skipped and named in their TODOs.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/serde-order.txt` passes (and `--all`): the tests run under Bazel unchanged; their `excluded` lines and TODO rows are gone.

### Delta

| Crate | Tests re-enabled | Today excluded in | TODO |
|---|---|---|---|
| `tddy-coding-agent-specs` (in-crate) | 1: `slots::cursor::tests::a_server_without_env_is_registered_without_an_env_block` (`unit_test_skips`) | `packages/tddy-coding-agent-specs/BUILD.bazel` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-agent-specs.md` |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Branch is based on `master`; run the list: the `-unit` target fails on that one test.
2. [ ] Change the assertion to compare `serde_json::from_str::<Value>` of both sides (or build the expected value with `json!`); `./test -p tddy-coding-agent-specs` passes under cargo.
3. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/serde-order.txt`, then `--all`.
4. [ ] TODO ✅ RESOLVED HERE; lesson 30 gains "closed by comparing values (#this PR)".

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/serde-order.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/serde-order.txt` exits 3: `tddy-coding-agent-specs-unit` runs 94 tests, 93 pass and `slots::cursor::tests::a_server_without_env_is_registered_without_an_env_block` FAILS at `src/slots/cursor.rs:200` — left `{"mcpServers":{"tddy-tools":{"command":…,"args":["--mcp"]}}}`, right `{… {"args":["--mcp"],"command":…}}}`: the same JSON with the keys in another order (`serde_json/preserve_order` unified on under Bazel, lesson 30).

`bazel/acceptance/serde-order.txt`:

```
# test(coding-agent-specs): compare the rendered cursor slot as JSON values, not key order (#bazel-rust-2 6/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/serde-order.txt
test  //packages/tddy-coding-agent-specs:tddy-coding-agent-specs-unit
```

### Excluded tests

Nothing new is excluded; a re-enabled test that fails for a cause this node does not own goes back with that cause.

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-serde-order-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (self-approved under the AFK mandate, orchestrator 2026-12-22)
- [x] TDD Red — write failing unit/integration tests (n/a: a Bazel-layer node; its acceptance list is its red)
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
