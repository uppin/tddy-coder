# Changeset: Bazel for the Rust crates — build and test seven domain library crates with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — seven crates; tddy-usage brings bundled libsqlite3-sys through crate_universe
**Snapshot mode:** full
**PR**: [#1294](https://github.com/uppin/tddy-coder/pull/1294) · **Branch**: `feature/bazel-rust/domain-libs` · **Title**: `build(bazel): build and test seven domain library crates with Bazel (#bazel-rust 3/11)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-domain-libs-initial-discovery.md`](./2026-12-22-bazel-rust-domain-libs-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- Code issues in this node's crates — **unrelated**: each is a code-shape finding; this node adds `BUILD.bazel` files with globbed sources and changes no Rust code except a Bazel-required path lookup. None is claimed by an open PR:
  - `tddy-log`: `packages/tddy-log/docs/code-issues/oversized-file-log-backend.md`
  - `tddy-graph`: `packages/tddy-graph/docs/code-issues/complexity-runner-run.md`
  - `tddy-credentials`: `packages/tddy-credentials/docs/code-issues/oversized-file-sessions.md`

## Affected packages

- [`tddy-log`](../../../packages/tddy-log/) — new `packages/tddy-log/BUILD.bazel`
- [`tddy-graph`](../../../packages/tddy-graph/) — new `packages/tddy-graph/BUILD.bazel`
- [`tddy-workflow`](../../../packages/tddy-workflow/) — new `packages/tddy-workflow/BUILD.bazel`
- [`tddy-agent-skills`](../../../packages/tddy-agent-skills/) — new `packages/tddy-agent-skills/BUILD.bazel`
- [`tddy-credentials`](../../../packages/tddy-credentials/) — new `packages/tddy-credentials/BUILD.bazel`
- [`tddy-code-analysis`](../../../packages/tddy-code-analysis/) — new `packages/tddy-code-analysis/BUILD.bazel`
- [`tddy-usage`](../../../packages/tddy-usage/) — new `packages/tddy-usage/BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-domain-libs.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-domain-libs.md)
- Guide (delivered by n1): `docs/dev/guides/bazel.md`
- Background: [`docs/dev/todo/2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md)

## Summary and background

Adds Bazel targets for seven wave-2 libraries that depend only on tddy-fs: log, graph, workflow, agent-skills, credentials, code-analysis, usage.

The streak `#bazel-rust` adds Bazel as a second build of the Rust workspace, beside nix + cargo, for this
host only: no CI job, nothing in the cargo build changes, and Bazel needs no nix. It goes up the real
dependency graph (`cargo metadata`) wave by wave, one Cargo package to one Bazel build target plus its
test targets, and leaves protobuf codegen beyond `tddy-rpc`, LiveKit/webrtc, Tauri, VMs, sandboxes and
tests needing external binaries, containers or a nix shell for later, each recorded as a TODO.

## Responsibility

- `packages/tddy-log/BUILD.bazel`
- `packages/tddy-graph/BUILD.bazel`
- `packages/tddy-workflow/BUILD.bazel`
- `packages/tddy-agent-skills/BUILD.bazel`
- `packages/tddy-credentials/BUILD.bazel`
- `packages/tddy-code-analysis/BUILD.bazel`
- `packages/tddy-usage/BUILD.bazel`
- the `MODULE.bazel` manifest lines of `tddy-log`, `tddy-graph`, `tddy-workflow`, `tddy-agent-skills`, `tddy-credentials`, `tddy-code-analysis`, `tddy-usage` (from `//:packages/<crate>/Cargo.toml` to `//packages/<crate>:Cargo.toml`), and any `crate.annotation` a third-party crate of these crates needs
- `bazel/acceptance/domain-libs.txt` — this node's acceptance list
- `.agents/skills/migration-to-bazel/SKILL.md` (created by #1292) — **add this PR's lessons learned**: anything that was not fluent — surprises, workarounds, dead ends, wrong premises in this plan (operator requirement, 2026-12-22). Edit only to add or correct lessons; another node's lesson is corrected, never deleted, unless this PR proves it wrong

## Boundaries

- No `BUILD.bazel` for a crate outside this node, and no change to another node's `BUILD.bazel`.
- No change to `bazel/rust.bzl` or `scripts/bazel-acceptance.sh` beyond what this node's crates strictly need — a macro change is raised with the bootstrap node's owner first and lands as its own commit, keeping existing callers working.
- No Rust change except a path lookup Bazel really needs (`CARGO_MANIFEST_DIR`, `include_str!`), and only when cargo, nix and CI stay green with it (orchestrator rule 1).
- No CI job, no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test` or `./dev`.
- No test that runs git, a workspace binary, a sandbox, docker or a nix tool — those are listed as `excluded` with a TODO.

## Placement

**Streak:** `#bazel-rust` — n3 of 11
**Unit:** stack `bootstrap` — position 3 of 11 (n1 · n2 · **n3** · n4 · n5 · n6 · n7 · n8 · n9 · n10 · n11)
**Base:** `feature/bazel-rust/leaf-crates` (n2)
**Snapshot mode:** full — the worktree builds Rust normally (the paths are Bazel and docs files plus Rust packages; `ci-web-only.ts` classifies them `full`)
**Why stacked:** its Bazel targets need targets from n1, so those nodes sit below it

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` #1292 bootstrap (`feature/bazel-rust/bootstrap`) | `tddy_rust_crate`, the runner, `//packages/tddy-fs` | every `BUILD.bazel` here calls `tddy_rust_crate`; the acceptance list runs through `scripts/bazel-acceptance.sh`; crate lines are edited in `MODULE.bazel`; depends on `tddy-fs` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/domain-libs.txt`, the acceptance list below;
- the TODO file of every crate whose tests the list marks `excluded`.

It fails because the listed packages have no `BUILD.bazel`: every label is unknown to `bazel query`. `/green` then adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 2 of 9
**Greenable independently:** once n1 are green: `bazel build` of this node's targets needs theirs to build (a behaviour need, not only a surface)
**Concurrent with:** n2
**Blocks:** n5, n7, n8, n9, n10, n11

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

- [ ] Bazel targets for `tddy-log`, `tddy-graph`, `tddy-workflow`, `tddy-agent-skills`, `tddy-credentials`, `tddy-code-analysis`, `tddy-usage` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/domain-libs.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier node regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green


## Technical changes

### State A

After n2: Bazel builds and tests the crates of n1–n2 (their acceptance lists pass under `scripts/bazel-acceptance.sh --all`). This node's crates have no `BUILD.bazel`; their `MODULE.bazel` manifest lines still read `//:packages/<crate>/Cargo.toml`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/domain-libs.txt` passes (and `--all` still passes): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO. cargo, nix, `./test` and CI unchanged and green.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps |
|---|---|---|---|---|---|
| [`tddy-log`](../../../packages/tddy-log/) | lib | 10 | 2 | — | `tddy-fs` |
| [`tddy-graph`](../../../packages/tddy-graph/) | lib | 9 | 1 | — | `tddy-fs` |
| [`tddy-workflow`](../../../packages/tddy-workflow/) | lib | 10 | 1 | — | `tddy-fs` |
| [`tddy-agent-skills`](../../../packages/tddy-agent-skills/) | lib | 10 | 1 | — | `tddy-fs` |
| [`tddy-credentials`](../../../packages/tddy-credentials/) | lib | 67 | 4 | — | `tddy-fs` |
| [`tddy-code-analysis`](../../../packages/tddy-code-analysis/) | lib | 37 | 3 | — | `tddy-fs` |
| [`tddy-usage`](../../../packages/tddy-usage/) | lib | 20 | 9 | — | `tddy-fs` |


## Implementation milestones

- [ ] `BUILD.bazel` per crate; `MODULE.bazel` manifest lines switched for these crates
- [ ] `bazel build` of every listed label green
- [ ] `bazel test` of every listed test label green; anything that needs an external binary moved to `excluded` + TODO
- [ ] `scripts/bazel-acceptance.sh --all` green; CI green on the PR
- [ ] Record lessons in the migration-to-bazel skill (`.agents/skills/migration-to-bazel/SKILL.md`)

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. Nothing new is written in
Rust: the acceptance is that the crates' **existing** tests run, unchanged, under Bazel.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build
and the existing tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier node's list; CI's cargo run proves the Bazel files broke
nothing in the cargo build. 

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/domain-libs.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

`bazel/acceptance/domain-libs.txt`:

```
# build(bazel): build and test seven domain library crates with Bazel (#bazel-rust 3/11)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/domain-libs.txt
build //packages/tddy-log:tddy-log
test  //packages/tddy-log:tddy-log-unit
test  //packages/tddy-log:test-fs_port
test  //packages/tddy-log:test-stdio_safety
build //packages/tddy-graph:tddy-graph
test  //packages/tddy-graph:tddy-graph-unit
test  //packages/tddy-graph:test-fs_port
build //packages/tddy-workflow:tddy-workflow
test  //packages/tddy-workflow:tddy-workflow-unit
test  //packages/tddy-workflow:test-fs_port
build //packages/tddy-agent-skills:tddy-agent-skills
test  //packages/tddy-agent-skills:tddy-agent-skills-unit
test  //packages/tddy-agent-skills:test-fs_port
build //packages/tddy-credentials:tddy-credentials
test  //packages/tddy-credentials:tddy-credentials-unit
test  //packages/tddy-credentials:test-credential_store_acceptance
test  //packages/tddy-credentials:test-fs_port
test  //packages/tddy-credentials:test-github_rejection_acceptance
test  //packages/tddy-credentials:test-sealed_format_unit
build //packages/tddy-code-analysis:tddy-code-analysis
test  //packages/tddy-code-analysis:tddy-code-analysis-unit
test  //packages/tddy-code-analysis:test-cancellation_acceptance
test  //packages/tddy-code-analysis:test-complexity_cache_acceptance
test  //packages/tddy-code-analysis:test-fs_port
build //packages/tddy-usage:tddy-usage
test  //packages/tddy-usage:tddy-usage-unit
test  //packages/tddy-usage:test-claude_binding_acceptance
test  //packages/tddy-usage:test-codex_binding_acceptance
test  //packages/tddy-usage:test-fs_port
test  //packages/tddy-usage:test-gather_acceptance
test  //packages/tddy-usage:test-no_agent_vocabulary
test  //packages/tddy-usage:test-opencode_binding_acceptance
test  //packages/tddy-usage:test-registry_acceptance
test  //packages/tddy-usage:test-token_summary_acceptance
test  //packages/tddy-usage:test-tree_guards_acceptance
```

**Red (pass 2, commit 2):** `scripts/bazel-acceptance.sh bazel/acceptance/domain-libs.txt` → exit 2, `ERROR: Bazel 'build' must be invoked from within a workspace` — the bootstrap node (#1292) is at its contract stage, so there is no `MODULE.bazel` yet; once it is green, every label fails as unknown until this node's `BUILD.bazel` files exist. The list validation passes: every `excluded` test is named by its TODO.

**Acceptance review (6e):** self-approved by the planner on the orchestrator's delegation (operator AFK, 2026-12-22), against its rules: every label is one of this node's crates' library / binary / in-crate test / `tests/*.rs` targets; every left-out test is `excluded` with a TODO naming it and the reason; nothing outside the minimal Bazel layer. **Unit/integration red:** none to write — the crates' existing tests are the acceptance, run by the `test` labels.

### Excluded tests

No test is excluded: every test file of this node's crates is planned as a Bazel test target.

## Decisions & trade-offs

- **Operator decisions (planning interview, 2026-12-22):** tests in scope are unit tests and integration tests that run on hexagonal ports / in-memory adapters (loopback inside the test process allowed), **including** the `fs_port.rs`-style guards that scan the crate's own `src/` (package files as test data); sandbox/process libraries build, their spawning tests are excluded with a TODO; disk cache capped at 10 GB; protoc via an 8th node (`#bazel-rust 6/11`); lib+bin packages map to `rust_library` + `rust_binary`; a crate whose third-party native build needs more than a crate_universe annotation is **excluded with a TODO and reported**, pre-approved.
- **Orchestrator direction (operator AFK, 2026-12-22):** keep the migration minimal — only a Bazel layer (`MODULE.bazel`, `BUILD.bazel`, `.bazelrc`, `.bzl`, scripts); restructure code only where Bazel really needs it, keeping cargo + nix + CI green; deps nix provides come through Bazel (rules_rust toolchain, BCR `toolchains_protoc`); at every fork take the recommended option and record it here; 6e self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is this node's "failing test": `build`/`test` labels that must pass, `excluded` test files with the TODO that records them. `scripts/bazel-acceptance.sh <list>` is the check; `scripts/bazel-acceptance.sh --all` re-checks every earlier node.
- **Exclusion detection is a heuristic** (grep for process spawning, workspace binaries, docker, git, sandboxes, excluded dev-dependencies). The implementer may move a listed test to `excluded` when it turns out to need any of those, writing it into the crate's TODO — never the other way without running it.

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-domain-libs-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Record lessons in the migration-to-bazel skill (`.agents/skills/migration-to-bazel/SKILL.md`)
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
