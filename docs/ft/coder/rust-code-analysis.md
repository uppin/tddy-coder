# Rust Code Analysis (CRAP, coverage, duplicate tests)

**Product area:** Coder / tddy-tools  
**Status:** Active  
**Updated:** 2026-12-26

## Summary

`tddy-tools analyze` provides deterministic Rust code quality targeting: llvm-cov per-test coverage capture, cyclomatic complexity via `syn`, CRAP scoring joined on `(file, declaration line)`, HTML reports, and duplicate/subset test detection from per-test region signatures. The library crate is `tddy-code-analysis`; there is no separate binary.

**v1 scope:** Rust only. No TypeScript, `hot-files`, large-file ranking, or `issues` intersection CLI. Coverage is invoked through `tddy-tools analyze`, not `tddy-build`. No CI gate on CRAP or coverage thresholds.

Complements `/analyze-clean-code` (LLM heuristic at PR-wrap). Run analysis **before** plan-driven restructuring.

## Entry points

Two front ends over one engine.

| Front end | Shape |
|---|---|
| `tddy-tools analyze …` | one operation per process, printing to a console |
| `tddy-index-daemon` | `Coverage`, `Report`, `DuplicateTests` and `Complexity` on `code_index.CodeIndexService`, over gRPC and stdio |

`Coverage` and `DuplicateTests` are **server-streaming**, because they are tens of minutes of
near-silence otherwise — 55.8 minutes for a `tddy-daemon` capture, ~22 for duplicate-tests — and the
phase a run is in is the only thing that distinguishes it from a hang. `Complexity` is unary: it is
the one analysis operation cheap enough to be, and cheaper still on a warm process.

**A capture stops when its client hangs up**, at the next test. The instrumented build before the first test
runs to its end. See [warm code-intelligence daemon](warm-code-intelligence-daemon.md).

## Complexity is cached by content, not by path

`file_complexity` is pure over the source text, so a warm process keeps each score against a hash of
the text it scored. Two files with identical contents are scored once; a file whose contents changed
is always rescored; and a path is never the key, because a path says nothing about whether the answer
is still true.

The command line installs a **pass-through** cache that keeps nothing, so `tddy-tools analyze`
behaves exactly as it always has. The cache is process-wide rather than per workspace root: content
addressing makes a per-root partition both unnecessary and wasteful across worktrees of one repo.

It is **bounded and least-recently-used**, at 8192 scored versions. The bound is a count of
*versions* rather than of files — the key is the content — so it is set to clear several passes over
the largest tree here with room for the working set of files under active edit: two successive
reports over one workspace must not evict each other's scores, and a day of editing must not
accumulate every version it produced. A file read again renews its entry, so the one an editor keeps
returning to is never the one dropped.

## CLI

```text
tddy-tools analyze coverage --path <crate-or-package> [--coverage-dir <dir>]
tddy-tools analyze report --path <crate-or-package> --coverage-dir <dir>
tddy-tools analyze duplicate-tests --coverage-dir <dir>
             [--out <dir>] [--min-signature <n>] [--subset-ratio <r>] [--include-test-sources]
```

`report` and `duplicate-tests` require coverage artifacts. If they are missing, the command fails with an instruction to run `analyze coverage` first (no silent empty report).

## Coverage capture

Given a Rust crate path, `analyze coverage`:

1. Builds the crate's tests with coverage instrumentation (the two ways below).
2. Lists the tests of each harness and runs each one by itself with `LLVM_PROFILE_FILE`.
3. Merges profiles and exports JSON via `llvm-cov` / `llvm-profdata`.
4. Writes normalized artifacts under the coverage directory.

A test runs from the package's own directory under cargo, as `cargo test` runs it, and from its runfiles under
Bazel.

Only the crate under analysis is instrumented, and only its sources are in the report.

### Who builds the tests

The crate's files decide, and nothing else: a crate with a `BUILD.bazel`, inside a workspace with a
`MODULE.bazel`, is built with **Bazel**; any other with **cargo**. A Bazel query or build that fails is the
capture's error. It never falls back to cargo.

| | cargo | Bazel |
|---|---|---|
| Harnesses | what `cargo test --no-run` builds | every `rust_test` target of the package, `manual` and `nonhermetic` ones included |
| Instrumentation | a generated `RUSTC_WRAPPER` | the workspace's `coverage-harness` config, filtered to the package |
| Where a test runs | the crate's directory, with the caller's environment | the target's runfiles, with the environment `bazel test` gives it |
| `llvm-cov`, `llvm-profdata` | from `PATH` (the nix dev shell) | the ones the workspace's Rust toolchain ships |
| Bazel or cargo | `cargo` from `PATH` | `TDDY_BAZEL`, else `bazel` or `bazelisk` from `PATH` |

A workspace captured through Bazel defines the config in its `.bazelrc`:

```text
build:coverage-harness --collect_code_coverage
build:coverage-harness --instrument_test_targets
build:coverage-harness --platform_suffix=coverage-harness
build:coverage-harness --build_runfile_links
```

`--platform_suffix` gives the instrumented build an output tree of its own, so it does not replace the normal
outputs, and only a command that names the config is affected. It costs disk and a second build of the crate's
dependencies: with every output on disk, the tree measures about 60 MB for `tddy-code-analysis` and 350 MB for
`tddy-supervisor` (340 tests). Trees of several crates share their dependencies. A Bazel server that alternates
between a capture and an ordinary build analyses the build graph again each time.

### What a capture does not run

Each is printed as a note, by name:

- an `#[ignore]`d test, unless the Bazel target's `args` hold `--ignored` or `--include-ignored`;
- under Bazel, a target that Bazel says is incompatible with this platform (it is not built);
- under Bazel, a test that the target's `args` filter out, as `bazel test` would;
- under Bazel, an integration test, a binary or a library's tests that no `rust_test` target of the package
  builds.

A `nonhermetic` target runs on this host outside Bazel's sandbox, with the host's `PATH`, and a note names what it
needs.

A package whose Bazel targets are all incompatible with the platform is an error.

### A failed test

A test that fails, one that lacks a capability of the host among them, does not stop the capture, and
`analyze coverage` exits 0. Its line stays on the console, the summary counts the failures, its `meta.json` says
`failed`, and a note names it: what it did not reach counts as uncovered.

A test that is killed or aborts writes no profile. It stops the capture, which names it.

**Artifacts:**

```
coverage/
  rust-coverage-final.json     # denominator: all regions + functions per file
  capture-notes.json           # the notes and the failed tests; `analyze report` repeats them
  per-test/<id>.meta.json      # test metadata (id, name, spec, line, status, duration)
  per-test/<id>.rust.json      # regions this test executed
  report.html                  # written by `analyze report`
  duplicate-tests/             # written by `analyze duplicate-tests`
    duplicate-tests.html
    subset-tests.html
```

`rust-coverage-final.json` records `functions: [{ name, line, count }]` per source file. Per-test IDs are `md5(spec + "\0" + name)` truncated to 16 hex chars.

For cargo, the nix dev shell provides `llvm-tools-preview` on the rust-overlay toolchain (`llvm-cov`, `llvm-profdata` on PATH). A Bazel capture needs neither nix nor cargo.

## Cyclomatic complexity

A `syn` visitor scores `fn`, methods, and closures independently. Decision points counted: `if`, `while`, `for`, `loop`, `match` arms, `if let`, `while let`, `&&`, `||`, `?`. Complexity is `1 + decision points` per function.

## CRAP scoring

Functions join coverage and complexity on **`(file, declaration line)`**, never function name:

```
CRAP(f) = complexity(f)² × (1 − coverage(f))³ + complexity(f)
```

Coverage is binary per function (entered or not). A covered function scores exactly its complexity. Join rate is reported so source-map/profile drift is visible.

The join does not reach 100%, whoever builds the tests. `llvm-cov` counts every closure as a function; the
complexity walker scores a closure only when its body is a block. A closure such as `.map(|x| x.id)` is therefore
unmatched. In `tddy-code-analysis` they are all of the unmatched, more than a quarter of the instrumented
functions.

`analyze report` writes `coverage/report.html` (the capture's notes, then the top CRAP leaderboard) and prints the
notes and a console summary, e.g. `CRAP: N function(s) scored, worst name (score) · join rate X%`.

## Duplicate and subset tests

Per-test signatures union branch and statement region keys (`s:` / `b:` prefixes). Counts are discarded. Exact groups use interned bitsets; strict subsets use an inverted index with configurable `min-signature` and `subset-ratio`.

## Agent skill

[`.agents/skills/analyze-code-issues`](../../../.agents/skills/analyze-code-issues/SKILL.md) — green baseline → `analyze coverage` → `report` → targeting note from the CRAP leaderboard (and duplicate-tests when useful) → **stop**; do not start restructuring.

## Related documentation

- [Rust code restructuring](rust-code-restructuring.md) — plan-driven refactors (run after analysis)
- [Feature prompt: agent skills](feature-prompt-agent-skills.md) — skill discovery
- [tddy-build](../build/tddy-build.md) — no v1 contract change; Rust crates remain analysis targets
- Package: [`packages/tddy-code-analysis/README.md`](../../../packages/tddy-code-analysis/README.md)

## Known limitations

- Duplicate-test comparison is within one coverage run.
- Binary per-function coverage makes CRAP coarser than a line-weighted variant.
- A real capture runs in CI through Bazel only, on `tddy-code-analysis` (`scripts/bazel-coverage-check.ts`, in the [Bazel check](../../dev/guides/ci.md#bazel-check), which does not run on every pull request). The cargo path has no real capture in CI.
- A harness with no test contributes no file: a library whose unit harness is empty is absent from the report.
- A test that spawns another instrumented program loses that program's coverage.
