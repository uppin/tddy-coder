# Changeset: Run the live rust-analyzer suites under Bazel with a pinned rust-analyzer

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 4 — two crates, a pinned download for four platforms, 58 slow suites
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 4/16
**PR:** [#1404](https://github.com/uppin/tddy-coder/pull/1404)

## Initial Discovery

[2026-12-26-bazel-only-rust-rust-analyzer-tests-initial-discovery.md](./2026-12-26-bazel-only-rust-rust-analyzer-tests-initial-discovery.md)

## Affected Packages

- **tddy-code-restructuring** (`packages/tddy-code-restructuring`): 58 excluded files run; the engine no longer
  believes a loading server
- **tddy-lsp** (`packages/tddy-lsp`): a server that exits fails its requests; rust-analyzer is started with cache
  priming off
- **tddy-index-daemon** (`packages/tddy-index-daemon`): `Warm` says ready only after it has searched the symbols
- **tddy-workspace-bins** (`packages/tddy-workspace-bins`): `toolchain` puts rust-analyzer on `PATH`

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-rust-analyzer-tests.md](../../ft/build/1-WIP/PRD-2026-12-26-bazel-only-rust-rust-analyzer-tests.md)
- [build/bazel.md](../../ft/build/bazel.md)
- [coder/rust-code-restructuring.md](../../ft/coder/rust-code-restructuring.md)

## Summary

`toolchain_on_path` also places rust-analyzer when Bazel names one. The 58 files are ordinary hermetic tests with `exclusive`-style resource limits, and the exclusion list for this crate is empty.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. 58 of the 150 test files Bazel leaves out need one thing: a `rust-analyzer` binary. They are the largest single reason the cargo test jobs still exist.

## Responsibility

This PR owns:

- `bazel/rust_analyzer.bzl`: rust-analyzer for the four host platforms, pinned by SHA-256, from the same release as the Rust toolchain
- `tddy_rust_crate(test_rust_analyzer = True)`
- `tddy_workspace_bins::toolchain::RUST_ANALYZER_ENV`, and `toolchain_on_path` placing that tool
- the serial group that keeps these suites from starving each other
- the defects these suites exposed (added by the orchestrator, 2026-12-26): a silent wait on a language server
  that had exited, an engine that wrote the tree while rust-analyzer was still loading, and a query that a loaded
  rust-analyzer could never answer

## Boundaries

This PR does not touch:

- how the shipped engine chooses between cargo and Bazel (restructure-bazel)
- the rust-analyzer the nix shell provides

## Placement

**Streak:** `#bazel-only-rust` — 4 of 16
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust
**Why standalone:** its branch needs no other open PR of the streak. 15/16 drop-cargo needs it on `master` and is cut only then.

## Dependencies

None. This PR needs nothing another open PR of the streak delivers.

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `bazel/rust_analyzer.bzl`: the pins' names and the module extension; values and body to fill in
- `tddy_workspace_bins::toolchain::{RUST_ANALYZER_ENV, rust_analyzer}`: the signature; body to implement

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test drives this node's own files, with a stand-in `bazel` where a build would run
**Concurrent with:** 1/16 release-build (#1398), 2/16 capability-tests (#1399), 3/16 desktop-linux (#1400), 5/16 excluded-tests (#1401), 6/16 rust-lint (#1402), 7/16 bazel-test-shards (#1403), 8/16 restructure-bazel (#1405), 9/16 coverage-bazel (#1406), 10/16 vm-tests (#1407)
**Blocks:** no open PR; 15/16 drop-cargo waits for it to land

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ✅ RESOLVED HERE — `2026-12-22-bazel-tests-tddy-code-restructuring.md` (deleted)

All 58 files run.

### ⚠ DURING — [2026-10-17-restructure-rust-analyzer-shares-target-with-the-compile-gate.md](../todo/2026-10-17-restructure-rust-analyzer-shares-target-with-the-compile-gate.md)

The fixtures' own `target/` lock waits remain; do not hide them with longer timeouts.

## Scope

- [x] Write `bazel/rust_analyzer.bzl` over `static.rust-lang.org`'s `rust-analyzer` component for the version `MODULE.bazel` pins.
- [x] Add `test_rust_analyzer` to the macro: the binary as data, `TDDY_TOOLCHAIN_RUST_ANALYZER` in the run environment.
- [x] Place it in `toolchain_on_path`; the sysroot's `rust-src` must be found too, or the standard library does not resolve.
- [x] Move the 58 files off `excluded_tests` in batches, running each batch with `--runs_per_test=3`.
- [x] Give them CPU and memory tags so the scheduler does not run a dozen indexers at once.
- [x] Delete the 58 `excluded` lines and the TODO file.
- [x] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [x] Guides and feature docs describe the new state
- [x] A server that exits fails its pending and later requests at once, saying how it ended (`tddy-lsp`)
- [x] An empty outline from a loading server is not believed: the engine waits, bounded by the loading silence
- [x] A document that is not on disk is closed only once the server has loaded
- [x] Nothing that needs types is asked of a loading server
- [x] rust-analyzer is started with cache priming off, by the restructure crate and `LspAllowList::rust_only`
- [x] `Warm` says ready only after the symbol searches that make a first reference search fast, and fails if
  either is not answered

## Technical Changes

### State A (Current)

`toolchain_on_path` places cargo, rustc and rustfmt. 58 files are `excluded_tests`; nextest runs them in a serial `rust-analyzer` group.

### State B (Target)

`toolchain_on_path` also places rust-analyzer when Bazel names one. The 58 files are ordinary hermetic tests with `exclusive`-style resource limits, and the exclusion list for this crate is empty.

### Delta (What's Changing)

- **User-facing**: before this, a restructure started on a cold server could move code without updating its
  callers, a rust-analyzer that exited left the command waiting in silence, and a cold server could refuse a query
  for good once it had loaded. A warm now takes longer (about 42 s on this repository) and leaves the next reference
  search fast; on a server nobody warmed, the first one takes about two minutes.

- **tddy-code-restructuring** (`packages/tddy-code-restructuring`): 58 excluded files run
- **tddy-workspace-bins** (`packages/tddy-workspace-bins`): `toolchain` puts rust-analyzer on `PATH`
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [x] Write `bazel/rust_analyzer.bzl` over `static.rust-lang.org`'s `rust-analyzer` component for the version `MODULE.bazel` pins.
2. [x] Add `test_rust_analyzer` to the macro: the binary as data, `TDDY_TOOLCHAIN_RUST_ANALYZER` in the run environment.
3. [x] Place it in `toolchain_on_path`; the sysroot's `rust-src` must be found too, or the standard library does not resolve.
4. [x] Move the 58 files off `excluded_tests` in batches, running each batch with `--runs_per_test=3`.
5. [x] Give them CPU and memory tags so the scheduler does not run a dozen indexers at once.
6. [x] Delete the 58 `excluded` lines and the TODO file.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments; unit for the Rust types.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing.

- `packages/tddy-workspace-bins/src/toolchain.rs`
  - line 162: a_named_rust_analyzer_is_found_under_the_runfiles_root
  - line 179: a_test_that_names_no_rust_analyzer_gets_none
- `scripts/rust-analyzer-pin.test.ts`
  - line 16: is the Rust toolchain's own release
  - line 32: is pinned by SHA-256 for %s
  - line 38: leave out no restructuring suite


## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- The component of the pinned Rust release, not the nightly rust-analyzer the nix shell has: the proc-macro server must match rustc.
- The two defects are fixed here and not in a PR of their own: this PR exposed them, its suites cannot pass
  without the fixes, and restructure-bazel (#1405) builds on it (orchestrator, 2026-12-26).
- **Cache priming is off**, because the end of priming cancels what is running and can leave a cycle the server never
  answers (measured: 7 of 303 replayed sessions with priming, 0 of 302 without). Rejected: `diagnostics.enable = false`
  also takes away the diagnostics a client pulls; advertising pull diagnostics stops only the server's own computation,
  not a query in flight from any caller, and needs `tddy-lsp` to merge `cargo check`'s pushed findings; opening the
  document only after the load covers the engine alone, and no reload. Accepted by the orchestrator, 2026-12-26.
- **`Warm` searches the symbols of the workspace (`""`) and of its dependencies (`*`)**, and either one failing fails
  it, because with priming off a loaded server computes each crate on first use (orchestrator, 2026-12-26). Neither
  query names anything, so both mean the same in every workspace, and no one query covers both. Each is bounded by
  the client's 600 s request limit; no caller puts a limit on the warm itself (`tddy-tools restructure warm`,
  `run-index-daemon --warm`, the daemon's code session). Seconds from starting the server on this repository (2760
  crates in the project, a developer host, load 3-22):

  | | graph loaded | warming | first find-references | first rename | second find-references |
  |---|---|---|---|---|---|
  | priming on, no warm query | 45-53 | - | 38-42 | 0.5-1.5 | 2-3 |
  | priming off, no warm query | 4-6 | - | 114-115 | 5 | 26-27 |
  | `""` alone | 4 | 26-27 | 62-64 | 0.4 | 2 |
  | `*` alone | 4 | 21 | 56 | 4.7 | 27 |
  | `""` and `*` (chosen) | 4 | 42 | 47 | 0.4 | 2 |
  | `""`, then references on the first symbol it found | 3 | 50 | 44 | 0.6 | 1.9 |

  The last row is not clearly better and needs a symbol picked from the results. A warm over a symbol name of this
  repository (`workspace/symbol TaskRegistry`) left the first find-references at 67 s. What could win the rest back
  later: priming on, with the server's own diagnostics turned into pulled ones and every caller held while the
  server loads (78 of 78 pull replays answered when the replays were stopped).
- Type requests are held in the engine before every send, rather than raising the `ContentModified` retry count: a
  loading server answers from part of the crate graph. This was first written as the fix for
  `extract_method_guard_lift`; it is not, and the suite failed again with it in place. The index daemon's navigation
  queries are not held; see the TODO.
- The 6 s `ContentModified` bound stays: the failures blamed on it were a poisoned cycle. The TODO that
  blamed a busy host, written by this PR, is deleted.
- `RustBackend::request` fell under sixty lines, so it leaves `DEFERRED_BY_BACKEND_FN_SIZES`.
- The close is held only for a document that is not on disk, the one case that stops the server, so resolving
  anchors against a cold server is no slower.
- Every suite runs `--test-threads=1`: the harness holds one server at a time, and some tests assert wall-clock
  bounds.
- Each suite reserves `cpu:2` and `resources:memory:3000`, so four CPUs run two at a time; its timeout is `moderate`
  when four times its longest measured run fits in 300 s, else `long` (8 of 58). Measured 2026-12-26, all 58 three
  times (174 runs, all passed) two at a time on four CPUs of a developer host other sessions were also loading (load
  4-24): longest run 109 s, 1815 s of suite time a round, about 15 minutes a round of wall time, peak 2880 MB for one
  suite with its server and cargo.
- Left as they are, because neither can write a wrong edit: an assist a busy server does not offer (the
  operation is refused) and semantic tokens for lost imports (asked after the warm-up wait).

## For wrap

- `packages/tddy-code-restructuring/docs/readiness-and-gates.md`: `settled_outline` and `locate_symbol` now end
  a loading wait by the loading-silence bound too, not by cancellation or an answer only; add that an empty
  outline is believed only of a server that is not loading, and the held `didClose`.
- `readiness-and-gates.md`: the waits no longer hover while the server loads; `REQUESTS_THAT_NEED_TYPES` are held.
- `tddy-lsp`: a server that exits fails its requests (`LspError::ServerExited`), keeping its panic message.
- `tddy-lsp` and `readiness-and-gates.md`: rust-analyzer is started with `cachePriming.enable = false`
  (`rust_analyzer_settings`), and why.

## Refactoring Needed

None recorded yet.

## Validation Results

None yet.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create PRD
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [x] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
