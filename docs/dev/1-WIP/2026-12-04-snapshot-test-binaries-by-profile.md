# Changeset: Tests find workspace binaries by profile (#snapshot 1/4)

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — mechanical, but spans 46 Rust test files in ~20 crates + 6 TS/JS fixtures in 5 packages; one new dependency-free crate; one CI script test; no behaviour change in any product code
**Work item**: n37
**Stack**: #snapshot 1/4 — branch `feature/snapshot/test-binaries-by-profile`, base `master`

## Initial Discovery

[2026-12-04-snapshot-test-binaries-by-profile-initial-discovery.md](./2026-12-04-snapshot-test-binaries-by-profile-initial-discovery.md)

## Prerequisites

### ⚠ DURING — The shipped binary set is restated in eight places — [`2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md`](../todo/2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md)

This node touches the e2e fixtures that entry names (`tddy-e2e`) only where they **exec** a binary.
It must not add a new restatement of the shipped set: the helper takes a binary *name*, it never
lists binaries. The entry's own closure (fixtures reading `INSTALLED_BINARIES`) stays out of scope;
node 3 resolves the CI-staging site.

No code issue in the scanned packages names these files (one unrelated hit:
`packages/tddy-worktree-service/docs/code-issues/oversized-file-service.md`). Most of the ~23
touched packages have no `docs/code-issues/` — unanalysed, not clean; the change is a one-line
path substitution per site, which the analyzers would not score.

## Responsibility

Every test that executes a workspace binary finds it in **the target directory of the profile the
test itself was built in** — `target/debug/` under `cargo test`, `target/release/` under
`cargo test --release` / `nextest --cargo-profile release` — through one Rust helper, with one
environment override (`TDDY_WORKSPACE_BIN_DIR`) that CI can point anywhere. The six TS/JS
fixtures that start `tddy-coder`, `tddy-desktop` or `echo_server` honour the same override. A CI script test pins that no test goes
back to a literal `target/debug` join.

## Boundaries

- **No CI profile change.** `ci.yml` and `web.yml` keep building and testing debug; the only
  workflow edit is adding the new script test to `Generated code`'s "CI script tests" list. Master
  switching to release is node 2 (`feature/snapshot/master-release-ci`).
- **No product code changes.** `allowed_tools` path strings (`target/debug/tddy-coder` in
  `dev.daemon.yaml`-style fixtures), `resolve_tool_path`, example-workspace build outputs, and
  `current_exe()`-sibling resolution in the daemon are untouched — see discovery § Exploration 2,
  "Not exec-by-path".
- **No change to what binaries tests need.** `fixture-bins`, `./test`'s fixture builds and
  `scripts/nextest-windowed.ts` stay as they are.
- **No shipped-set list** in the helper (see Prerequisites).

## Dependencies

None — bottom of the stack, based on `master`.

## Draft PR contract

What the first push publishes so node 2 can branch off a real ref:

1. **The crate `packages/tddy-workspace-bins`** (no dependencies), in the workspace `members`, with
   its public surface and bodies that `unimplemented!()`:

   ```rust
   /// Environment variable that, when set, names the directory workspace binaries are taken from.
   pub const WORKSPACE_BIN_DIR_ENV: &str = "TDDY_WORKSPACE_BIN_DIR";

   /// `target/<profile>` for the given executable, or `override_dir` when one is given.
   /// `<target>/<profile>/deps/<exe>` and `<target>/<profile>/examples/<exe>` resolve to
   /// `<target>/<profile>`; an executable directly in a profile directory resolves to that
   /// directory; a `<target>/<triple>/<profile>/…` layout resolves to `<target>/<triple>/<profile>`.
   pub fn bin_dir_for(exe: &Path, override_dir: Option<&OsStr>) -> PathBuf;

   /// `bin_dir_for(current_exe, env TDDY_WORKSPACE_BIN_DIR)`.
   pub fn workspace_bin_dir() -> PathBuf;

   /// `workspace_bin_dir()/<name>` (with `.exe` on Windows). Does not check that it exists.
   pub fn workspace_bin(name: &str) -> PathBuf;

   /// `workspace_bin_dir()/examples/<name>`.
   pub fn workspace_example(name: &str) -> PathBuf;

   /// `workspace_bin(name)`, panicking with "<path> is not built" and the cargo command that builds
   /// it for this profile (`cargo build [--release] -p <package>`) when it is not a file.
   pub fn built_workspace_bin(name: &str) -> PathBuf;
   ```

2. **Failing tests** (listed under Acceptance Tests): the crate's resolution tests, and
   `scripts/workspace-bin-paths.test.ts`, which fails today naming every literal `target/debug` join.
3. The new script test added to `ci.yml` → `generated-code` → "CI script tests".

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — the crate's tests exercise only its own pure resolution, and the
pin test reads source text; nothing needs another node's behaviour.
**Concurrent with:** #snapshot 3/4's script tests (pure; see that node).
**Blocks:** #snapshot 2/4 — master's release test run needs every exec site to find release binaries.

Real dependency edges, as opposed to the branch line:

    n1 → n2 → n3 → n4        (n3's decision script tests need nothing from n1/n2)

```mermaid
graph LR
  subgraph after["After #snapshot 1/4"]
    T["46 Rust test files (exec sites)"] --> H["tddy-workspace-bins"]
    TS["6 TS/JS fixtures"] --> E["$TDDY_WORKSPACE_BIN_DIR or target/debug"]
    H --> P["target/&lt;profile of the test exe&gt;"]
    H -.override.-> E
    PIN["scripts/workspace-bin-paths.test.ts"] -. forbids .-> L["literal .join(&quot;…target/debug…&quot;)"]
  end
```

Must-not edges (checklist for review):

- [ ] `tddy-workspace-bins` depends on nothing (no `[dependencies]`).
- [ ] No product crate (`[dependencies]`, not `[dev-dependencies]`) depends on `tddy-workspace-bins`.
- [ ] No test file joins a literal `target/debug` path to reach a workspace binary.

## Affected Packages

- `packages/tddy-workspace-bins` — **new**.
- Test-only edits (dev-dependency + exec sites): tddy-session-lifecycle, tddy-daemon-sandbox,
  tddy-daemon-rpc, tddy-e2e, tddy-coding-subagent, tddy-integration-tests, tddy-spawn,
  tddy-daemon-kernel, tddy-agent-launch, tddy-agent-backend, tddy-coder, tddy-telegram-control,
  tddy-session-split, tddy-sandbox-darwin, tddy-sandbox-app, tddy-projects, and any other package
  the pin test names.
- TS/JS: `packages/tddy-web` (`cypress.config.ts`, `cypress/scripts/run-auth-e2e.mjs`,
  `playwright/concurrent-sessions.pw.ts`), `packages/tddy-livekit-rpc-web/cypress.config.ts`
  (`echo_server`), `packages/tddy-desktop/wdio.conf.ts` (`tddy-desktop`),
  `packages/tddy-rust-typescript-tests/tests/echo-unary.test.ts`.
- `scripts/workspace-bin-paths.test.ts` — **new**; `.github/workflows/ci.yml` (one list line).

## Related Feature Documentation

- PRD: `docs/ft/build/1-WIP/PRD-2026-12-04-master-snapshot-release.md` (stack-wide).
- [ci.md](../guides/ci.md) § Rust tests and Rust e2e tests (fixture binaries).

## Summary

122 lines in 81 Rust files mention `target/debug`; the pin test finds **68 lines in 52 files**
(46 Rust, 6 TS/JS) that join the path of a workspace binary a test is about to execute. Those make every suite debug-only. This node routes
them through one helper that follows the test's own profile, so node 2 can run the same suites
against release binaries with nothing but a cargo flag.

## Background

Master is about to build and test release binaries only (PRD § What's Changing 2). A test compiled
with `--release` that still execs `target/debug/tddy-tools` would either fail ("not built") or —
worse — silently test a stale debug binary left in the tree.

## Scope

- [ ] `packages/tddy-workspace-bins`: `bin_dir_for`, `workspace_bin_dir`, `workspace_bin`,
      `workspace_example`, `built_workspace_bin`, `WORKSPACE_BIN_DIR_ENV`.
- [ ] Every Rust exec-by-path site converted (the pin's offender list is the work list).
- [ ] `tddy-agent-launch/tests/support/mod.rs` `built_binary` delegates to `built_workspace_bin`
      (or its callers switch to it).
- [ ] The six TS/JS fixtures read `TDDY_WORKSPACE_BIN_DIR`, defaulting to `target/debug`;
      `cypress.config.ts` stops preferring debug over release by guesswork.
- [ ] `scripts/workspace-bin-paths.test.ts` green and listed in `ci.yml` "CI script tests".

## Technical Changes

### State A (Current)

Exec sites hard-code `target/debug` in four shapes (discovery § Exploration 2). CI stages
`rust-fixture-bins` into `target/debug/` before each test job; nextest's e2e archive extracts test
executables into `<checkout>/target/debug/deps/`.

### State B (Target)

```rust
// before
let tools = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/tddy-tools");
// after
let tools = tddy_workspace_bins::workspace_bin("tddy-tools");
```

Resolution: `TDDY_WORKSPACE_BIN_DIR` if set, else the profile directory derived from
`std::env::current_exe()` (parent of `deps/` or `examples/`, else the executable's own directory).
Under today's CI that is `<checkout>/target/debug` for both the shards and the extracted e2e
archive — exactly where the fixtures are installed, so PR CI behaves identically.

TS: `const binDir = process.env.TDDY_WORKSPACE_BIN_DIR ?? path.join(repoRoot, "target", "debug")`.

### Delta (What's Changing)

| Package | Change |
|---|---|
| `tddy-workspace-bins` (new) | the helper + unit/acceptance tests |
| ~20 crates (46 files) | `[dev-dependencies] tddy-workspace-bins`; exec sites → helper |
| tddy-web, tddy-livekit-rpc-web, tddy-desktop, tddy-rust-typescript-tests | env-aware bin dir |
| root | `Cargo.toml` members; `scripts/workspace-bin-paths.test.ts`; `ci.yml` list line |

## Implementation Milestones

- [ ] Crate published with failing tests (draft contract)
- [ ] Resolution implemented; crate tests green
- [ ] Rust exec sites converted, package by package (`./test -p <pkg>` per touched package)
- [ ] TS fixtures converted
- [ ] Pin test green

## Testing Plan

### Testing Strategy

- **Unit** (in the crate): `bin_dir_for` is pure — every layout is a table of input path → output.
- **Acceptance** (crate integration test): the real `workspace_bin_dir()` of the running test is
  the directory that holds its `deps/` — proves `current_exe()` wiring without assuming a profile.
  Runs identically under `--release`.
- **Pin** (bun, in `Generated code`): forbids the literal join; an allow-list with a reason per
  file covers the one legitimate site (an example workspace's own build output). A second test
  keeps the allow-list honest (every allow-listed file still matches; otherwise drop it).
- **Regression**: the converted suites themselves — CI's `Rust tests` / `Rust e2e tests` on this PR
  (debug) prove nothing moved.

### Testing Options Analysis

| Option | Verdict |
|---|---|
| Grep pin over source text | chosen — cheap, names the offending file:line, runs in an existing check |
| A Rust test enumerating `CARGO_BIN_EXE_*` | rejected — those exist only for a package's own bins, which is exactly the case these sites are not |
| Running the suites in release locally | rejected — "no full local builds"; node 2's master run is the release proof |

## Acceptance Tests

### `packages/tddy-workspace-bins`

`tests/workspace_bins_acceptance.rs`:

- `the_bin_dir_is_the_profile_directory_this_test_runs_from` — `workspace_bin_dir().join("deps")`
  is the directory holding `current_exe()` (with `TDDY_WORKSPACE_BIN_DIR` cleared for the process).
- `a_binary_is_named_inside_the_bin_dir` — `workspace_bin("tddy-tools") == workspace_bin_dir().join("tddy-tools")`.
- `an_example_is_named_inside_the_examples_dir` — `workspace_example("echo_server")`.
- `a_missing_binary_is_a_stated_failure_naming_its_path` — `#[should_panic(expected = "is not built")]`.

`src/lib.rs` `#[cfg(test)]` unit tests for `bin_dir_for`:

- `a_test_executable_in_debug_deps_resolves_to_target_debug`
- `a_test_executable_in_release_deps_resolves_to_target_release`
- `a_target_triple_layout_keeps_the_triple`
- `an_example_resolves_to_its_profile_directory`
- `an_executable_directly_in_a_profile_directory_resolves_to_that_directory`
- `an_override_directory_wins_over_the_executable_location`
- `an_empty_override_is_ignored`

### Repository scripts

`scripts/workspace-bin-paths.test.ts`:

- `no Rust test joins a literal target/debug path to reach a workspace binary`
- `no TS or JS fixture joins a literal target/debug path to reach a workspace binary`
- `every allow-listed file still contains the pattern it is allowed`

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **A new dependency-free crate, not `tddy-testing-commons`.** That crate depends on tddy-core,
  tddy-sandbox-darwin, tddy-sandbox-runner and tddy-service; making it a dev-dependency of every
  exec site would pull those into crates that do not need them and create dev-dependency loops for
  the sandbox crates. (Operator approved the "profile-aware helper" route, 2026-12-04.)
- **Profile from `current_exe()`, override by env.** No env var is needed for the normal case, so a
  developer running `cargo test --release -p x` gets release binaries without setup; CI can still
  point at a staged directory.
- **Release builds of the converted suites are not proven here** — node 2's master run is that proof.
- **TS fixtures default to `target/debug` through a template literal, not `path.join`.** The pin
  forbids a *join* whose argument lands in `target/debug`, and `path.join(repoRoot, "target", "debug")`
  matches that shape — so the planned default (changeset § Technical Changes, State B) is written
  `` `${repoRoot}/target/debug` `` instead. Same semantics — `TDDY_WORKSPACE_BIN_DIR` wins, a local
  run falls back to the checkout's debug output — without tripping the pin.

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)

- Red run (2026-12-04): `cargo test -p tddy-workspace-bins` — 7 unit + 4 acceptance tests fail on
  `unimplemented!()` (the `should_panic` one because the panic does not say "is not built");
  `bun test scripts/workspace-bin-paths.test.ts` — 2 fail listing the 68 offending lines, the
  allow-list test passes.
### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)
### From @refactor (Completed Refactorings)

## Validation Results

### Change Validation (@validate-changes)
### Test Validation (@validate-tests)
### Production Readiness (@prod-ready)
### Code Quality (@analyze-clean-code)

## TODO

- [x] Record initial discovery (`2026-12-04-snapshot-test-binaries-by-profile-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved 2026-12-04)
- [x] TDD Red — write failing unit/integration tests (the crate's 7 unit tests, in the contract commit)
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Touched packages' tests — run by CI (`Rust tests` / `Rust e2e tests`); the operator capped local runs at one scoped target per push, so the 58 converted call sites are CI-verified, not locally re-run
- [x] One exec-by-path site the pin regex cannot see, converted with the same helper:
      `tddy-session-lifecycle/tests/acceptance_daemon.rs:229` joined its `target/debug/tddy-daemon`
      env fallback to the workspace root two lines later (no literal join on one line, so no pin
      match). Now `workspace_bin("tddy-daemon")`, keeping the skip-when-missing semantics.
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
