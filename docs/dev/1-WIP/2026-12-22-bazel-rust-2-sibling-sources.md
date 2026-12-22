# Changeset: Bazel for the Rust crates, streak 2 — give the architecture tests the sibling crates' sources they read

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 3 — the macro plus the root package, two crates' tests; the satellite tests run cargo over a checkout assembled in the runfiles
**Snapshot mode:** full
**PR**: [#1306](https://github.com/uppin/tddy-coder/pull/1306) · **Branch**: `feature/bazel-rust-2/sibling-sources` · **Title**: `build(bazel): give the architecture tests the sibling crates' sources they read (#bazel-rust-2 1/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-sibling-sources-initial-discovery.md`](./2026-12-22-bazel-rust-2-sibling-sources-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-core.md`](../todo/2026-12-22-bazel-tests-tddy-core.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-tests-tddy-daemon-extensions.md`](../todo/2026-12-22-bazel-tests-tddy-daemon-extensions.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-core`](../../../packages/tddy-core/)
- [`tddy-daemon-extensions`](../../../packages/tddy-daemon-extensions/)
- Bazel layer: `bazel/rust.bzl`, `bazel/acceptance/sibling-sources.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-sibling-sources.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-sibling-sources.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Every `tddy_rust_crate` declares a `<name>-cargo-files` filegroup (its `Cargo.toml` and the files cargo reads to find its targets), the root package exports the same for the crates not on Bazel yet, and the five architecture tests that read sibling crates — `tddy-core`'s three `*_shape` tests and `tddy-daemon-extensions`' two `*_is_a_satellite` tests — get them as test data and run under Bazel.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `bazel/rust.bzl`: `tddy_rust_crate` declares `<name>-cargo-files` — `Cargo.toml`, `build.rs`, `src/**`, `tests/**`, `benches/**`, `examples/**` of the package (each glob `allow_empty`) — for every caller, no new argument
- root `BUILD.bazel`: a `cargo-files-off-bazel` filegroup of the same files for every workspace package that has **no** `BUILD.bazel` yet, as an explicit list (a glob from the root would also pick up the JS packages' `src/`)
- `packages/tddy-core/BUILD.bazel`, `packages/tddy-daemon-extensions/BUILD.bazel` and `packages/tddy-remote-shell/BUILD.bazel`: the three, two and one tests come out of `excluded_tests` (`one_ssh_spawn_site` joined in pass 2: it scans sibling crates' `src`, found by n5 #1308); their `test_data` names the filegroups they read (for the satellites: every crate's, plus `//:Cargo.toml`, `//:Cargo.lock`)
- `bazel/acceptance/sibling-sources.txt`; the five `excluded` lines leave `core-crates.txt` and `rpc-transports.txt`
- the two TODOs it closes, deleted at wrap (`2026-12-22-bazel-tests-tddy-core.md`, `2026-12-22-bazel-tests-tddy-daemon-extensions.md`)

## Boundaries

- No change to what the five tests assert; a path lookup that Bazel genuinely needs is the only Rust change allowed, with its own cargo test
- Does not move any crate onto Bazel
- No crate moves onto Bazel here; no CI job; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`
- Never forces a test green: a file that fails for a cause this node does not own goes back to `excluded` with that cause

## Placement

**Streak:** `#bazel-rust-2` — n1 of 19
**Unit:** stack `sibling-sources` — position 1 of 10 (**n1** · n2 · n7 · n9 · n10 · n12 · n14 · n17 · n18 · n19)
**Base:** `master` (stack root)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** root of stack `sibling-sources`; n2, n7, n9, n10, n12, n14, n17, n18, n19 depend on it

## Dependencies

None: this node depends on no other node of the streak, and is based on `master`.

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/sibling-sources.txt` with the six `test` labels (the sixth, `tddy-remote-shell` `one_ssh_spawn_site`, added by a third commit in pass 2)
- `packages/tddy-core/BUILD.bazel` and `packages/tddy-daemon-extensions/BUILD.bazel` without those five `excluded_tests` entries, so the targets exist
- Red reason: each test reads `CARGO_MANIFEST_DIR/../<crate>/Cargo.toml` (or runs `cargo metadata --no-deps` over the checkout) and the sibling files are not in its runfiles — `has no manifest — the crate does not exist yet` / cargo `failed to read …/Cargo.toml`

## Green wave

**Wave:** 1 of 7
**Greenable independently:** yes — its tests need only `master` plus its own changes
**Concurrent with:** n2, n3, n4, n5, n6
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

- [ ] The re-enabled tests pass under `scripts/bazel-acceptance.sh bazel/acceptance/sibling-sources.txt`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes
- [ ] Every test still left out carries its real cause in its TODO; closed TODOs marked ✅ RESOLVED HERE
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `master` (or the predecessor in its stack), these crates are on Bazel with the tests below excluded or skipped and named in their TODOs.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/sibling-sources.txt` passes (and `--all`): the tests run under Bazel unchanged; their `excluded` lines and TODO rows are gone.

### Delta

| Crate | Tests re-enabled | Today excluded in | TODO |
|---|---|---|---|
| [`tddy-core`](../../../packages/tddy-core/) | 3: `core_facade_shape.rs`, `core_foundations_shape.rs`, `session_store_shape.rs` | `bazel/acceptance/core-crates.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-core.md` |
| [`tddy-daemon-extensions`](../../../packages/tddy-daemon-extensions/) | 2: `livekit_is_a_satellite.rs`, `telegram_is_a_satellite.rs` | `bazel/acceptance/rpc-transports.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-extensions.md` |
| [`tddy-remote-shell`](../../../packages/tddy-remote-shell/) | 1: `one_ssh_spawn_site.rs` (added in pass 2 from n5 #1308: it scans every crate's `src` for ssh spawns) | `bazel/acceptance/runtime-libs.txt` | `docs/dev/todo/2026-12-22-bazel-tests-tddy-remote-shell.md` (row only; n5 #1308 closes the rest) |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `master` (`/pr-stack-rebase`); `scripts/bazel-acceptance.sh bazel/acceptance/sibling-sources.txt` fails as the contract says (record the first failing assertion per test).
2. [ ] In `bazel/rust.bzl`, declare `<name>-cargo-files` in `tddy_rust_crate` (globs `allow_empty = True`, lesson 7); own commit, existing callers unchanged.
3. [ ] In the root `BUILD.bazel`, add `cargo-files-off-bazel` for the packages with no `BUILD.bazel` (take the list from `cargo metadata` minus `find packages -name BUILD.bazel`, lesson 6), with a comment saying every crate-move node removes its crates from it.
4. [ ] Give `tddy-core`'s three shape tests `test_data` with the `-cargo-files` of the crates they read (`grep -rn 'parent()' packages/tddy-core/tests`, lesson 33) and run them.
5. [ ] Give the two satellite tests every crate's `-cargo-files`, `cargo-files-off-bazel`, `//:Cargo.toml`, `//:Cargo.lock`, and the toolchain cargo (`test_run_env` `CARGO`, lesson 37). If `cargo metadata --no-deps` still fails, read its error: a `[workspace] exclude` path or a `[[bin]] path` outside a package needs its file in the runfiles too.
6. [ ] Run the list until green; then `--all`.
7. [ ] Negative control: drop one crate's filegroup from a satellite test's `test_data`; the test must fail naming that crate. Restore.
8. [ ] Remove the five `excluded` lines from `core-crates.txt` / `rpc-transports.txt`; mark both TODOs ✅ RESOLVED HERE (wrap deletes them).
9. [ ] Record the lessons in the skill (§ Lessons learned, with this PR's number); guide § *Conventions* gains the `-cargo-files` target and the rule below.
10. [ ] State the rule every later crate-move node follows in the guide: a crate that gains a `BUILD.bazel` leaves `cargo-files-off-bazel` and its `-cargo-files` joins the satellites' `test_data`, in the same PR.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/sibling-sources.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/sibling-sources.txt` exits 3 — all five targets build and FAIL, each for this node's missing runfiles: `session_store_shape` panics ``packages/tddy-session-store` has no manifest — the crate does not exist yet`` and ``packages/tddy-session-actions/Cargo.toml` could not be read: No such file or directory``; `core_facade_shape` / `core_foundations_shape` fail the same way on the sibling manifests they read; both satellite tests fail on `cargo metadata` over a checkout that is not in their runfiles. Baseline on the same branch before the contract: `core-crates.txt` + `rpc-transports.txt` pass (45 tests).

`bazel/acceptance/sibling-sources.txt`:

```
# build(bazel): give the architecture tests the sibling crates' sources they read (#bazel-rust-2 1/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/sibling-sources.txt
test  //packages/tddy-core:test-core_facade_shape
test  //packages/tddy-core:test-core_foundations_shape
test  //packages/tddy-core:test-session_store_shape
test  //packages/tddy-daemon-extensions:test-livekit_is_a_satellite
test  //packages/tddy-daemon-extensions:test-telegram_is_a_satellite
test  //packages/tddy-remote-shell:test-one_ssh_spawn_site
```

### Excluded tests

Nothing new is excluded; a re-enabled test that fails for a cause this node does not own goes back with that cause.

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **One filegroup per crate from the macro, plus one root filegroup for crates not on Bazel**, rather than a `BUILD.bazel` stub per off-Bazel crate: stubs would collide (add/add) with every crate-move node; the root list instead shrinks by one line per moved crate, in the node that moves it.
- **Root of the main stack:** every crate-move node above it must keep the satellite tests green as its crates move (n1's rule), so n1 sits below them; the cost is that n2 waits for n1 to merge (flattening).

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-sibling-sources-initial-discovery.md`)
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
