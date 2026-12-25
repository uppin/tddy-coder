# 2026-12-25 — Adopt flat-dependency policy, `:api` subpackage support, and Bazel guard

**Type:** Feature (build & architecture infrastructure)
**Branch:** `feature/bazel-rust-3/flat-dependencies-policy` (standalone off `master`)
**PR:** [#1357](https://github.com/uppin/tddy-coder/pull/1357)
**Snapshot mode:** full
**Status:** ✅ Landed as specified below, except the 12-edge re-measure, which lands as a follow-up commit after #1358 merges (guard 42/43 until then, failing only on #1358's edges).
**Complexity**: 4 — policy guide faithful to tinker-studio, 137-crate classification & shrink-only allowlist with its lock, `tddy_rust_api` / `tddy_rust_crate(has_api, testonly)` macro support, Python guard over a `genquery` + line counter, and real-crate proof (`tddy-credentials/api` → `tddy-credential-sync/api` → `tddy-accounts`)
**Snapshot mode:** full
**PR**: [#1357](https://github.com/uppin/tddy-coder/pull/1357) · **Branch**: `feature/bazel-rust-3/flat-dependencies-policy` · **Title**: `build(bazel): adopt flat-dependency policy, :api subpackage support, and guard`

## Initial Discovery

Full codebase exploration and empirical Cargo + Bazel `:api` proof that grounded this plan: [initial-discovery.md](./2026-12-24-flat-dependencies-policy-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **ℹ INFORMATIVE**: Lists the 18 remaining `_OFF_BAZEL` crates; their rows in `tools/flat-dependencies/allowlist.json` carry `waits_for` the PR of `#1340`–`#1348` that brings them onto Bazel, so those PRs never add a row.
- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — **➕ RECORDED HERE**: the order of the splits of the 11 packages over 10,000 lines.
- **Code issues:** `packages/tddy-credential-sync/docs/code-issues/`, `packages/tddy-accounts/docs/code-issues/`, and `packages/tddy-fs/docs/code-issues/` contain **0 claimed issues** blocking this change.
- **Lesson numbering coordination:** Highest lesson on `origin/master` (`7fcde248d`) is **69** (`#1355`, merged). Open PR `#1362` holds **67–68**. This PR takes **Lesson 70** (verify against `origin/master` at `/green`).

## Flat-dependency classification & edges

Per the policy this PR introduces ([guide](../guides/flat-dependencies.md), planning rules 1, 10 and 11):

| Package / target | Class | Role in this PR |
|---|---|---|
| `tddy-credentials` | deep module | Gains `//packages/tddy-credentials/api` (`AccountId`, `ProviderId`: two newtypes, no crypto) |
| `//packages/tddy-credentials/api` | interface (by its name) | New |
| `tddy-credential-sync` | deep module | Gains `//packages/tddy-credential-sync/api` |
| `//packages/tddy-credential-sync/api` | interface (by its name) | New: `AccountSyncSummary`, `PeerTransport`, `PeerId`, `RecordKey`, `PeerAdvertisement`, `SignedAdvertisement`, `WrappedRecords`, `Ack`, `TransportError` |
| `tddy-accounts` | deep module | Its library **and its tests** depend on `//packages/tddy-credential-sync/api` only (they use `AccountSyncSummary` alone) |
| `tddy-fs` (or `tddy-fs-testing` after Split PR 2) | deep module (reclassified) / library for tests | `production_code_in` scans `api/` beside `src/` |
| `//tools/flat-dependencies:*` | outside `packages/`; Python tests | Guard and line counter |

- **Edges added** (rule 11 — each names an `:api`):
  - `//packages/tddy-credentials:tddy-credentials` → `//packages/tddy-credentials/api` — its own interface.
  - `//packages/tddy-credential-sync:tddy-credential-sync` → `//packages/tddy-credential-sync/api` — its own interface.
  - `//packages/tddy-credential-sync/api` → `//packages/tddy-credentials/api` — interface → interface.
  - `//packages/tddy-accounts:tddy-accounts` (and its tests) → `//packages/tddy-credential-sync/api`, replacing the edge to
    the implementation.
- **Edges cut:** `tddy-accounts` → `tddy-credential-sync` (production). It has no row in the allowlist, which is State B.
- **This PR adds no edge from a deep module to the implementation of another, and it adds no allowlist row.** The
  baseline it establishes is the measured graph (§ Where the debt is), not an addition.
- **Size (rule 10)** — production lines before (2026-12-25), and the treatment:

  | Target | Production lines before | After | Treatment |
  |---|---|---|---|
  | `tddy-credentials` | 1,756 | about 1,700 (+ `:api` ~60) | none |
  | `tddy-credential-sync` | 725 | about 550 (+ `:api` ~180) | none |
  | `tddy-accounts` | 2,362 | ~2,362 | none |
  | `tddy-fs` | 1,478 | ~1,485 | none |

## Affected packages

- [`tddy-credential-sync`](../../../packages/tddy-credential-sync/) (adds `api/` subpackage)
- [`tddy-credentials`](../../../packages/tddy-credentials/) (adds `api/` subpackage for `AccountId`, `ProviderId`)
- [`tddy-accounts`](../../../packages/tddy-accounts/) (switches to `//packages/tddy-credential-sync/api`)
- [`tddy-fs`](../../../packages/tddy-fs/) (`testing::production_code_in` scans `api/` alongside `src/`)
- Bazel & tooling: `docs/dev/guides/flat-dependencies.md`, `tools/flat-dependencies/{BUILD.bazel,crates.json,allowlist.json,guard.py,guard_test.py,lines.py,lines_test.py,api_diamond_wiring_test.rs}`, root `BUILD.bazel` (`FLAT_DEPENDENCY_PACKAGES`, genquery `//:flat_dependency_rules`), `bazel/{rust.bzl,python_test.bzl}`, `bazel/acceptance/flat-dependencies-policy.txt`, `scripts/flat-dependencies-check.sh`, `AGENTS.md`, `.agents/skills/migration-to-bazel/SKILL.md`, `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-24-flat-dependencies-policy.md`](../../ft/build/1-WIP/PRD-2026-12-24-flat-dependencies-policy.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) · [`docs/dev/guides/bazel.md`](../guides/bazel.md)
- Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Adopt the flat-dependency policy of `tinker-studio` (`docs/architecture/flat-dependencies.md` and `tools/flat-dependencies/` there) across all 137 Rust workspace crates of `tddy-coder`, adapted to this repository: the `api/` of a package as a Cargo module and a Bazel target, Bazel on developer hosts only, no CI job. Add `:api` support to `bazel/rust.bzl`, prove it on a real crate pair, and ship the guard as a Bazel test over a `genquery`, so that every later PR — starting with `#1340`–`#1348` — cannot add an edge from a deep module to another's implementation or an allowlist row without a red test.

**2026-12-25 — re-made faithful to the source.** The first version was planned from a summary, without the source. § Gaps fixed against the source lists what changed.

## Responsibility

- `docs/dev/guides/flat-dependencies.md`: the policy — the operator's two rules, the classes, the rule per target, interfaces, size (treatments, parts of a crate, `whole`, tests-only parts, packages over the limit), depth target, allowlist and its lock, edges no row may hold, classification with its judgement calls and corrections, metrics, planning rules 1–11, the guard
- `tools/flat-dependencies/crates.json`: the class of every one of the 137 crates, by path; no per-target overrides
- `tools/flat-dependencies/allowlist.json`: 597 `P` rows (110 waiting) and 70 `T` rows (25 waiting; split PR 2 deleted `T57`/`T65`/`T67`/`T68`) of deep → deep edges, numbered, with `waits_for` on the rows of crates still off Bazel (P1–P411 / T1–T55 original + P412–P580 / T56–T70 from the 9 stateful crates + P581–P597 / T71–T74 from `tddy-log`, `tddy-graph`, `tddy-usage`, `tddy-process-capture`; never renumbered)
- `tools/flat-dependencies/guard_test.py`: `MAY_STAY`, the lock of the allowlist (row number + edge), the repository tests and the rule on small graphs
- `tools/flat-dependencies/guard.py`: the guard (red stub in this commit)
- `tools/flat-dependencies/lines.py` + `lines_test.py`: the line counter of § Size (ported, implemented: the numbers of this changeset come from it)
- Root `BUILD.bazel`: `FLAT_DEPENDENCY_PACKAGES` and `genquery(name = "flat_dependency_rules")`, which the guard test reads
- `bazel/python_test.bzl`: `deps` and `env` (with `$(rootpath …)`) on the zero-dependency Python test rule
- `bazel/rust.bzl`: `tddy_rust_api(...)`, `tddy_rust_crate(has_api = True, testonly = True)`, `api-cargo-files` wiring, `_drop_upgraded_apis`
- `scripts/flat-dependencies-check.sh`: runs the guard and line tests nix-free, and lists the packages over or near the limit (information only)
- Real-crate proof: `packages/tddy-credentials/api/`, `packages/tddy-credential-sync/api/`, `tddy-accounts` on `//packages/tddy-credential-sync/api`, `tddy-fs` scanning `api/`
- `AGENTS.md` pointer; `.agents/skills/migration-to-bazel/SKILL.md` lesson

## Boundaries

- **Standalone off `master`:** lands FIRST before `#1340`–`#1348` (`gh stack #1349`) rebase onto `master`; NOT registered in `gh stack #1349`
- Does not move any of the 18 `_OFF_BAZEL` crates onto Bazel (`#1340`–`#1348` own them)
- Does not add any CI workflow job (Bazel stays host-only; cargo stays the build of record)
- Does not add any external dependency to `MODULE.bazel`, `Cargo.toml`, or `Cargo.lock`
- Does not split the 11 packages over 10,000 lines: the size rule is a planning rule, and the order of their splits is a TODO record
- Does not cut the 15 remaining edges no row may hold (guide § Edges no row may hold): two separate split PRs off `master` cut them and land **before** `#1357`, in sequence (order: split PRs → `#1357` → wave-3 rebase)

## Placement

**Streak:** standalone prerequisite for `#bazel-rust-3` (`#1340`–`#1348`)
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — touches Bazel, tooling, and proof Rust crates (`scripts/ci-web-only.ts` classifies as `full`)
**Why standalone:** lands first on `master` so all of `#1340`–`#1348` can rebase onto `master` and consume `tddy_rust_api`, `tddy_rust_crate(has_api, testonly)`, `crates.json`, `allowlist.json`, and `scripts/flat-dependencies-check.sh` without unstacking `gh stack #1349`.

## Dependencies

None — standalone PR off `master`.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| *(none)* | — | — | touch any `_OFF_BAZEL` crate of `#1340`–`#1348` |

## Draft PR contract

The first push of this PR (Commit 2 — never this PR's deliverable):

- Complete policy document (`docs/dev/guides/flat-dependencies.md`), 136-crate classification (`tools/flat-dependencies/crates.json`), numbered baseline allowlist (`tools/flat-dependencies/allowlist.json`) and its lock `MAY_STAY`, for operator review
- Public API stub in `tools/flat-dependencies/guard.py` raising `NotImplementedError("TODO(flat-dependencies-policy): implement")`
- Fully implemented failing test suite `tools/flat-dependencies/guard_test.py` (43 tests, ported from tinker-studio's) and the implemented line counter `lines.py` + `lines_test.py`, wired via `tools/flat-dependencies/BUILD.bazel`, `bazel/python_test.bzl` and the root `genquery`
- Failing runner `scripts/flat-dependencies-check.sh` and failing acceptance list `bazel/acceptance/flat-dependencies-policy.txt` (red on `guard_test`, and on the missing `//packages/tddy-credentials/api`, `//packages/tddy-credential-sync/api` and `//tools/flat-dependencies:api_diamond_wiring_test`)
- **STOP at Step 6e** for operator acceptance-test review before `/green`!

## Green wave

**Wave:** 0 (prerequisite — standalone off `master`, lands before `#1340`–`#1348` rebase onto `master`)
**Greenable independently:** yes — depends on nothing unmerged on `master`
**Concurrent with:** standalone off `master`
**Blocks:** `#1340`–`#1348` (`gh stack #1349`), which rebase onto `master` after this PR merges

## State A (current state at `origin/master` `23d90ad3d`)

- 118/136 Rust workspace crates build and test under Bazel; 18 remain `_OFF_BAZEL` (`#1340`–`#1348`).
- `bazel/rust.bzl` has `tddy_rust_crate` with no `:api` subpackage macro, no `has_api`, no `testonly` and no `_drop_upgraded_apis`.
- No flat-dependency policy, class table, allowlist or guard exists.
- Measured with the source's rules and the operator's 2026-12-25 reclassifications (98 deep modules, 7 libraries, 3 contracts, 13 wiring, 8 libraries for tests, 7 wiring tests-only): **597 deep → deep production edges** (110 waiting for `#1340`–`#1348`) and **74 test-only ones** (25 waiting), plus **15 edges no row may hold** (12 cut in Split PR 1, 3 cut in Split PR 2, both landing before `#1357`). 11 packages are over 10,000 production or test lines, counted without blank lines and comments.
- `packages/tddy-fs/src/testing.rs::production_code_in` walks only `crate_dir/src`.

## State B (target state when green)

- `docs/dev/guides/flat-dependencies.md` published and linked from `AGENTS.md`.
- `crates.json` classifies all 137 crates (98 deep, 7 library, 3 contract, 13 wiring, 9 library for tests, 7 wiring tests-only); `allowlist.json` holds **597 `P` and 70 `T` rows** (split PR 2 deleted the 4 `T` rows whose only edge was the tests' dev-dependency on `tddy-fs`), equal to `MAY_STAY`, none stale.
- Every target of a library for tests or a wiring node (tests only) on Bazel is `testonly = True`.
- All 15 edges no row may hold have landed via the two pre-landing split PRs off `master` (Split PR 1: tests & test kits; Split PR 2: libraries do no I/O) before this PR rebases and goes green (`#1359` merged; `#1358`'s 12 land before `#1357`).
- `bazel/rust.bzl` provides `tddy_rust_api`, `tddy_rust_crate(has_api = True, testonly = True)`, `api-cargo-files` and `_drop_upgraded_apis`.
- `packages/tddy-credentials/api/` and `packages/tddy-credential-sync/api/` prove `:api` end-to-end; `tddy-accounts` and its tests depend only on `//packages/tddy-credential-sync/api`; `//tools/flat-dependencies:api_diamond_wiring_test` proves type unification across the diamond.
- `tddy_fs_testing::production_code_in` scans `api/` beside `src/` (pinned by `disk_io_in_the_interface_is_reported_too` in `tddy-fs-testing`).
- `guard.py` passes every test of `//tools/flat-dependencies:guard_test` (43), `lines_test` passes (5), and `scripts/flat-dependencies-check.sh` exits 0.
- `.agents/skills/migration-to-bazel/SKILL.md` records the lesson (next free number at `/green`).

## Green steps

1. **`bazel/rust.bzl` `:api` support:** `tddy_rust_api(...)`, `has_api = False`, `testonly = False` passed to every target of the crate, `api-cargo-files` wiring into `<name>-cargo-files` and `package_files`, and `_drop_upgraded_apis` (E0464 when `dev_deps` swaps an `:api` for the implementation — needed only where a `T` row stands; the proof needs none). **No `bin_deps`**: a program that joins implementations is in a wiring package.
2. **`testonly = True`** on every target of the libraries for tests and wiring nodes (tests only) on Bazel (`tddy-acp-stub`, `tddy-demo-tui`, `tddy-git-stub`, `tddy-livekit-testkit`, `tddy-sandbox-fixtures`, `tddy-test-hosts`, `tddy-testing-commons`, `tddy-tui-testkit`, `tddy-workspace-bins`, `tddy-integration-tests`, `tddy-sandbox-testkit`, `tddy-vm-testkit`), and on the fixture binaries `bin-fake_lsp`, `bin-stdio-echo-fixture`, `bin-execute-tool-stdio-fixture`.
3. **Re-measure after the split PRs land** (`#1358` merges first, then `#1359` rebases onto `master` and merges; then this PR rebases onto `master`). The allowlist only shrinks, so the rebase **deletes** rows and **never adds** one:
   1. Rebase onto `master`; resolve `bazel/python_test.bzl` (identical in all three PRs) and the `tddy-fs` `testing` feature `#1359` removed (this PR's `crates.json` and guide keep no reference to it).
   2. Register `packages/tddy-fs-testing` (from `#1359`) in `crates.json` as `library_for_tests` with its path and a note, and confirm it is in `_ON_BAZEL` of the root `BUILD.bazel` (`FLAT_DEPENDENCY_PACKAGES` is that list), so the genquery reads it; it gets `testonly = True` with the others in step 2.
   3. Run the real guard (step 6, or the scratch port until then) over the live graph and Cargo members, and list: (a) **rows whose edge is gone** — expected: `T` rows of deep modules whose only edge to `tddy-fs` was the dev-dependency for `tests/fs_port.rs`, and rows that only the tests moved out of `tddy-vm`, `tddy-sandbox-darwin`, `tddy-daemon-rpc`, `tddy-connectrpc` and `tddy-model-registry` held; (b) **rows whose kind changed** (`P` → `T` when only a test still has the edge); (c) **edges without a row**.
   4. Delete each (a) row from `allowlist.json` **and** its `MAY_STAY` line in `guard_test.py`; its number is never used again. A (b) row is deleted and its edge is checked again: it stays legal only under a row of the kind it now is, which would be a new row — so stop and ask the operator (expected: none).
   5. **(c) must be empty.** Both split PRs were planned so that every edge they add already has a row (measured 2026-12-25 against `0abba44043`: `#1358`'s `::testing` homes, `#1359`'s readers deleted rather than moved). An edge without a row means a split PR drifted from its plan: fix it there in a follow-up before this PR lands, never with a row here.
   6. Confirm the 15 edges no row may hold are gone (the guard lists none) and that the two pin tests, `//tools/flat-dependencies-cuts/test_support:test_support_cuts_test` and `//tools/flat-dependencies-cuts/libraries:library_io_cuts_test`, pass on `master`.
   7. Update the numbers everywhere they are stated — guide § Allowlist baseline and § Edges no row may hold, § Metrics (before and after), State B here, the PRD, the PR body — and re-run `lines.py` for the size tables (tests move between packages in `#1358`; see `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`). Update the guide line that cites `tddy_fs::testing::production_code_in` to `tddy_fs_testing::production_code_in`.
   8. Post on `#1340`–`#1348` the list of deleted row numbers; a wave-3 PR that cites one (in its changeset, its cuts or a `waits_for`) drops the citation when it rebases.
4. **Extend `production_code_in` (`tddy-fs-testing` after Split PR 2, or `tddy-fs`):** scan `crate_dir/api` beside `crate_dir/src`, with a unit test.
5. **Prove `:api` on real crates:** `packages/tddy-credentials/api/` (`AccountId`, `ProviderId`) and `packages/tddy-credential-sync/api/` (deps `//packages/tddy-credentials/api` only), each re-exported by its implementation through `mod _api_dispatch`; `tddy-accounts` (library and tests) on `//packages/tddy-credential-sync/api`; `tools/flat-dependencies/api_diamond_wiring_test.rs` + `rust_test(name = "api_diamond_wiring_test")`.
6. **Implement `guard.py`** as the port of tinker-studio's guard (`edges`, `node_of`, `by_crate`, `reached_from`, `classes`, `allowlist`, `members`, `problems`), adapted: packages below `packages/`, the `api/` subpackage as `<crate>:api`, `crates.json` / `allowlist.json` instead of Markdown tables, Cargo members for the crates off Bazel, the texts and tools outside `packages/` of `TEXTS` / `TOOLS`. Python 3.9 standard library only.
7. **Verify:** `scripts/flat-dependencies-check.sh` and `scripts/bazel-acceptance.sh bazel/acceptance/flat-dependencies-policy.txt` exit 0. *(Runner notes from red verification: (i) `scripts/bazel-acceptance.sh` aborts on target-pattern errors before its test phase — intentional fail-fast, so run existing test labels directly if checking partial progress before `:api` targets exist; (ii) `scripts/flat-dependencies-check.sh` currently runs under `set -e` and stops on a red `guard_test` before printing the Rule 10 size list — decide at `/green` whether to capture the test exit code and still print the informational size list before exiting non-zero.)*
8. **Negative controls:** `crate::crypto::hmac_sha256` in `tddy-credential-sync/api/summary.rs` fails `bazel build //packages/tddy-credential-sync/api` (E0433); `std::fs::read("x")` there fails `//packages/tddy-credential-sync:test-fs_port`; a new row, a reused row number and a forbidden edge each fail `guard_test`. Restore each.
9. **`AGENTS.md` and the `migration-to-bazel` lesson** (next free number against `origin/master`).
10. **Bazel regression + scoped gates:** `scripts/bazel-acceptance.sh --all`; cargo gates are CI's.
11. **Wrap & mark ready:** `/validate-changes` → `/pr-wrap`; record the metrics of the guide § Metrics in the PR body, before and after.

## Acceptance tests (red contract)

- `tools/flat-dependencies/guard_test.py` (`//tools/flat-dependencies:guard_test`, 43 tests; red on `NotImplementedError` from `guard.py`):
  - `Repository` (3): the live graph follows the policy; every workspace crate has one known class; the allowlist and `MAY_STAY` say the same.
  - `Reading` (7): edges between targets of two packages; `:api` stands apart (`//packages/<crate>/api:api` is `<crate>:api`); the `api/` subpackage belongs to its crate, a part is a package of its own; inside a package only library and `:api` edges count; test-only when only tests have it; what a dependency's tests have is not reached; `crates.json`, `allowlist.json` and Cargo members are read.
  - `Rule` (33): every permitted and forbidden pair of classes in production and in tests; `:api` and interface crates; two implementations in one package; a program in a deep module judged as its package; parts and a `whole` part; a wiring-level test of a deep module; a package the query does not read; aliases; targets outside `packages/` (texts and tools); libraries for tests; rows permit only their kind; rows that no row may hold; stale rows; rows waiting for a PR; the lock; **a deleted row's number never used again**; classes of crates on and off Bazel.
- `tools/flat-dependencies/lines_test.py` (`:lines_test`, 5 tests; green — the counter is implemented in this commit)
- `bazel/acceptance/flat-dependencies-policy.txt` (checked with `scripts/bazel-acceptance.sh`)
- `scripts/flat-dependencies-check.sh`

## Gaps fixed against the source (2026-12-25)

| Area | Before (planned from a summary) | Now (as tinker-studio has it) |
|---|---|---|
| Classes | 5: `library`, `testonly`, `interface`, `deep_module`, `wiring`, plus an invented `build_script` | library / contract, library for tests, interface, deep module, wiring node, wiring node (tests only). Build scripts and proc macros are judged as their package |
| What a library may depend on | libraries **and interfaces** | libraries and contracts only |
| Tests | `testonly` and every `rust_test` "may depend on any class" | **A test follows the rule**: a deep module's tests use libraries, contracts, interfaces, libraries for tests and its own fakes; a test that needs a real second module is a wiring-level test in a tests-only wiring package. The baseline gains the 55 `T` rows it had left out |
| Library for tests | "any class" | libraries and contracts only, `testonly = True` everywhere, no program may depend on it |
| Per-target rule | per target, but with 10 `target_overrides` reclassifying `bin-*` targets | class from the package and from the name `api` only; no overrides; a program joining implementations lives in a wiring package (`-cli` crate or `whole` part) |
| Interfaces | layout and "no logic" | + re-export by the implementation, no forwarding functions, methods only the implementation needs stay there, `alias` is no API, interface crates `tddy-<module>-interface` need a deep module; the Cargo-module + Bazel-subpackage mechanism kept, and the deviation from the source (`api/Cargo.toml`) stated with its consequence (Cargo does not isolate `api/`; Bazel does) |
| Allowlist | label pairs, "shrink-only" checked against an optional `--base-allowlist` | numbered `P`/`T` rows between packages; `MAY_STAY` lock in `guard_test.py` with the row number, so a new row **and a reused number** fail; `waits_for` for crates off Bazel instead of checking `Cargo.toml`; a list of edges no row may hold |
| Size | frozen `size_caps` ceilings failing the guard | a planning rule (rule 10) with **ground-softening** and **sweep**, 9,000 near the limit, split-PR contents, `lines.py` (blank lines and comments not counted, `api/` apart), *Packages over the limit* (11, not 16) and a TODO for their order |
| Parts of a crate, `whole` | absent | `packages/<crate>/<part>/` registration, `whole` wiring part, tests-only parts |
| Depth target | absent | ≤ 1 deep implementation per chain, ≤ 5 hops, ≤ 2 library hops; today 24, 29, 3 |
| Planning rules | one combined rule | rules 1–11 (rule 9 has no counterpart here; its number is kept) |
| Corrections | absent | a class change needs a reason; § Corrections records four |
| Metrics | absent | baseline table, recorded in a PR body before and after |
| The guard's input | a shell pipe of `bazel query` into a CLI | a `genquery` the Bazel test reads, as the source does; the script runs the tests |

## Where the debt is (edge clusters)

Rows by the package they point at — the implementations others reach into (`P` / `T`, after the 2026-12-25 reclassifications):

| Reached package | `P` rows | Fix that clears the cluster |
|---|---|---|
| `tddy-fs` | 68 | Split `Fs` port contract from `DiskFs`/`AsyncFs` adapter (`tddy-fs/api`) |
| `tddy-service` | 40 | Its services behind an `:api` (or the shared types down into a contract) |
| `tddy-core` | 39 | `tddy-core` is a facade; its consumers move to the crates it re-exports, or to their `:api` |
| `tddy-task` | 29 | `tddy-task/api` |
| `tddy-daemon-kernel` | 23 | `tddy-daemon-kernel/api` |
| `tddy-git-exec` | 20 | `tddy-git-exec/api` |
| `tddy-github` | 16 (+2 `T`) | `tddy-github/api` |
| `tddy-discovery` | 14 | `tddy-discovery/api` |
| `tddy-host-service`, `tddy-remote-shell`, `tddy-worktree-service` | 11 each | an `:api` each |
| `tddy-coding-agent-specs`, `tddy-session-activity`, `tddy-build` | 10 each | an `:api` each |
| `tddy-changeset` (tests) | 8 `T` | an in-memory fake or a library for tests |

Rows by the package they come from — the deep modules that reach most (`P`): `tddy-session-lifecycle` 46, `tddy-daemon-rpc` 37, `tddy-agent-launch` 36, `tddy-session-split` 21, `tddy-coder` 20, `tddy-session-agents` 18, `tddy-tools` 15, `tddy-session-activity` 14. Three of the top four are also over the size limit, and two (`tddy-session-lifecycle`, `tddy-daemon-rpc`) come onto Bazel in `#1343` and `#1345`, whose re-plans start the cuts.

## Classification concerns (resolved 2026-12-25)

- **`tddy-service`: library → deep module.** Added 42 `P` rows and 1 `T` row.
- **Nine stateful/I-O crates (`tddy-fs`, `tddy-task`, `tddy-git-exec`, `tddy-sandbox`, `tddy-stdio`, `tddy-session-store`, `tddy-actions`, `tddy-metrics`, `tddy-pty`) → deep module.** Operator settled (2026-12-25); appended `P412`–`P580` (169 `P`) and `T56`–`T70` (15 `T`) without renumbering. Longest library chain dropped from 3 to 2 (`tddy-tauri-rpc` → `tddy-rpc` → `tddy-limits`).
- **Four additional I-O/stateful crates (`tddy-log`, `tddy-graph`, `tddy-usage`, `tddy-process-capture`) → deep module.** Operator settled (2026-12-25); appended `P581`–`P597` (17 `P`) and `T71`–`T74` (4 `T`) without renumbering. Eliminated 5 forbidden edges (4 from Split PR 2 and `tddy-usage` → `tddy-coding-agent-specs` from Split PR 1, now `T74`).
- **`tddy-tui-testkit`: library for tests → wiring node (tests only).** Operator settled (2026-12-25); wraps real `tddy_service::VirtualTuiSession` for `tddy-e2e` and `tddy-livekit-compat-tests`, clearing 3 of the original 11 forbidden edges without code changes.
- **Wiring nodes that may hold behaviour** — `tddy-demo-runner` ("orchestrator"), `tddy-daemon` (6,167 production lines), `tddy-tools-cli`. The guard cannot see behaviour in a wiring node; reviewers should.

## Settled decisions (operator, 2026-12-25)

1. The 9 stateful/I-O libraries plus `tddy-log`, `tddy-graph`, `tddy-usage`, and `tddy-process-capture` are `deep_module`s (`P412`–`P597` and `T56`–`T74` appended; existing numbers never changed).
2. `tddy-tui-testkit` is `wiring_tests_only` (clears 3 forbidden edges).
3. All 15 remaining edges no row may hold are cut in **two separate split PRs off `master` that land BEFORE `#1357`** (order: `#1358` → `#1359` → `#1357` → wave-3 rebase):
   - **`#1358` (Split PR 1 — tests & test kits, `feature/flat-deps/cut-test-support-edges`):** cuts 12 edges (`tddy-testing-commons` → `tddy-core`/`tddy-git-exec`/`tddy-task`/`tddy-sandbox`, `tddy-test-hosts` → `tddy-actions`, `tddy-acp-stub` → `tddy-fs`, `tddy-session-lifecycle` → `tddy-test-hosts`, `tddy-model-registry` → `tddy-daemon`, `tddy-daemon-rpc` → `tddy-room-testkit`, `tddy-sandbox-darwin` → `tddy-sandbox-testkit`, `tddy-vm` → `tddy-vm-testkit`, `tddy-connectrpc` → `tddy-service`).
   - **`#1359` (Split PR 2 — libraries do no I/O, `feature/flat-deps/cut-library-io-edges`):** cuts 3 edges (`tddy-limits` → `tddy-fs`, `tddy-workflow` → `tddy-fs`, `tddy-rpc` → `tddy-metrics`).

## Changes for the wave-3 re-plan

What `#1340`–`#1348` must do differently from their current plans (also in the PR body):

1. **Allowlist format:** rows are between packages, not labels, and numbered — `{"row": "P12", "from": "tddy-x", "to": "tddy-y", "waits_for": "#1343"}`. A cut deletes the row **and** its `MAY_STAY` line in `guard_test.py`; numbers are never reused. The rows of the crate a PR brings onto Bazel carry its number in `waits_for`; when the crate arrives, each such row must match a live edge or be deleted.
2. **Tests follow the rule.** A crate brought onto Bazel must not get a `dev_deps` on another deep module's implementation unless a `T` row already stands for that edge. A test that needs real modules goes to a tests-only wiring part (`packages/<crate>/whole/<name>/`), class `wiring_tests_only`.
3. **No `bin_deps`, no target overrides.** A `rust_binary` in a deep module's package is judged as that package. A program that joins implementations moves to a wiring package (an existing `-cli` crate or a `packages/<crate>/whole` part).
4. **`testonly = True`** on every target of a library for tests or a wiring node (tests only) a PR brings onto Bazel: `tddy-room-testkit` (#1340), `tddy-e2e` and `tddy-livekit-compat-tests` (#1344).
5. **Edges no row may hold that arrive with a crate:** `tddy-daemon-rpc` → `tddy-room-testkit` (tests; #1345 and #1340), `tddy-session-lifecycle` → `tddy-test-hosts` (production `pub mod test_util`; #1343 — `testonly` on `tddy-test-hosts` makes Bazel itself refuse it), `tddy-model-registry` → `tddy-daemon` (tests; #1347). The PR that brings the edge onto Bazel cuts it.
6. **Class names:** `testonly` is gone — `library_for_tests` or `wiring_tests_only`; `contract` exists; `crates.json` rows are matched by `path`. `tddy-service` is a deep module.
7. **The `:api` mechanism is unchanged** (`packages/<crate>/api` Bazel subpackage, `tddy_rust_api`, `mod _api_dispatch`), and its target is named `//packages/<crate>/api`. A new `api/` subpackage or part is added to `FLAT_DEPENDENCY_PACKAGES` in the root `BUILD.bazel` (with the crate's move from `_OFF_BAZEL`), or the guard names it as unread.
8. **Guard names:** `//tools/flat-dependencies:guard_test` (reads `//:flat_dependency_rules`) and `:lines_test`; `scripts/flat-dependencies-check.sh` runs both. There is no `guard.py` CLI, no `--base-allowlist` and no `size_caps`.
9. **Each changeset states** classes, edges as targets, the two confirmations, and the production lines before/after with the treatment (rules 1, 10, 11). `tddy-session-lifecycle` (18,982) and `tddy-daemon-rpc` (24,803) are over the limit: their PRs say which treatment applies. The PR body records the metrics before and after.

## TODO

- [x] Record initial discovery (`2026-12-24-flat-dependencies-policy-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation (`PRD-2026-12-24-flat-dependencies-policy.md`)
- [x] Create changeset (this document)
- [x] Create failing acceptance tests (`tools/flat-dependencies/guard_test.py`, `scripts/flat-dependencies-check.sh`, `bazel/acceptance/flat-dependencies-policy.txt`)
- [x] Re-make the policy and tests faithful to tinker-studio (2026-12-25; § Gaps fixed against the source)
- [x] Run acceptance tests (verify they fail for the right reason)
- [ ] USER REVIEW — acceptance tests (Step 6e — STOP HERE; awaiting operator review, incl. § Open decision)
- [ ] TDD Green — Green steps 1–10
- [ ] Update documentation with progress
- [ ] Validate changes (/validate-changes)
- [ ] Final wrap & mark ready (/pr-wrap)

