# Changeset: Adopt flat-dependency policy, `:api` subpackage support, and Bazel guard

**Date**: 2026-12-24
**Status**: 🚧 In Progress
**Type**: Feature (build & architecture infrastructure)
**Complexity**: 4 — policy guide, 136-crate classification & shrink-only baseline allowlist, `tddy_rust_api` / `tddy_rust_crate(has_api, bin_deps)` macro support, Python guard + Bazel test + runner, and real-crate proof (`tddy-credential-sync` → `tddy-accounts`)
**Snapshot mode:** full
**PR**: [#1357](https://github.com/uppin/tddy-coder/pull/1357) · **Branch**: `feature/bazel-rust-3/flat-dependencies-policy` · **Title**: `build(bazel): adopt flat-dependency policy, :api subpackage support, and guard`

## Initial Discovery

Full codebase exploration and empirical Cargo + Bazel `:api` proof that grounded this plan: [initial-discovery.md](./2026-12-24-flat-dependencies-policy-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **ℹ INFORMATIVE**: Lists the 18 remaining `_OFF_BAZEL` crates whose pre-existing violation edges are baselined in `tools/flat-dependencies/allowlist.json` so `#1340`–`#1348` never add an allowlist entry.
- **Code issues:** `packages/tddy-credential-sync/docs/code-issues/`, `packages/tddy-accounts/docs/code-issues/`, and `packages/tddy-fs/docs/code-issues/` contain **0 claimed issues** blocking this change.
- **Lesson numbering coordination:** Highest lesson on `origin/master` (`aeca289a4`) is **65** (`#1339`). Open PR `#1354` holds **66**, and open PR `#1355` reserves **67**. This PR reserves **Lesson 68** (verify against `origin/master` at `/green`).

## Flat-dependency classification & edges

Per the policy introduced by this PR:

| Crate / Target | Class | Role in this PR |
|---|---|---|
| `tddy-credential-sync` (`//packages/tddy-credential-sync:tddy-credential-sync`) | `deep_module` | Proof crate: exposes `//packages/tddy-credential-sync/api:api` (`interface`) |
| `//packages/tddy-credential-sync/api:api` | `interface` | New `:api` subpackage (`AccountSyncSummary`, `PeerTransport`, wire value types & `TransportError`) |
| `tddy-accounts` (`//packages/tddy-accounts:tddy-accounts`) | `deep_module` | Consumer switched from `//packages/tddy-credential-sync` to `//packages/tddy-credential-sync/api` |
| `tddy-fs` (`//packages/tddy-fs:tddy-fs`) | `library` | `production_code_in` extended to scan `api/` alongside `src/` |
| `//tools/flat-dependencies:guard_test`, `:api_diamond_wiring_test` | `testonly` | Guard test suite and diamond wiring proof test |

- **Edges added:**
  - `//packages/tddy-credential-sync:tddy-credential-sync` (`deep_module`) → `//packages/tddy-credential-sync/api:api` (`interface`) — **allowed**.
  - `//packages/tddy-credential-sync/api:api` (`interface`) → `//packages/tddy-credentials:tddy-credentials` (`deep_module` — Wait: see allowlist note below! `RecordKey` carries `tddy_credentials::{AccountId, ProviderId}` until `tddy-credentials/api` is carved out; alternatively `tddy-credential-sync/api` carries `RecordKey` with `tddy_credentials` OR `tddy-accounts` cuts `tddy-accounts -> tddy-credential-sync` and `tddy-credential-sync/api -> tddy-credentials` is evaluated before green — see § Open design decision below!).
  - `//packages/tddy-accounts:tddy-accounts` (`deep_module`) → `//packages/tddy-credential-sync/api:api` (`interface`) — **allowed**.
- **Allowlist impact:** Establishes the shrink-only baseline (372 edges after cutting `//packages/tddy-accounts:tddy-accounts -> //packages/tddy-credential-sync:tddy-credential-sync` from the 373 pre-existing baseline; 16 legacy >10,000-line ceilings). **Adds 0 new implementation-to-implementation edges.**

> **Important check on `//packages/tddy-credential-sync/api` → `//packages/tddy-credentials`:**
> `RecordKey` in `tddy-credential-sync/src/transport.rs` uses `tddy_credentials::{AccountId, ProviderId}`, and `tddy-credentials` is classified `deep_module` (it holds Argon2id/AEAD vault implementation). An `interface` (`:api`) may **not** depend on a `deep_module`! Therefore, during `/green`, **either**:
> 1. Split `//packages/tddy-credentials/api` (`AccountId`, `ProviderId` value types — 2 tiny newtypes with zero crypto logic!) in the same proof PR so `//packages/tddy-credential-sync/api` depends only on `//packages/tddy-credentials/api` (`interface -> interface`, 100% pure!), **or**
> 2. Keep `RecordKey`/`PeerTransport` on `tddy-credentials/api` so ZERO `interface -> deep_module` edge ever exists in the allowlist!
> Option (1) (`tddy-credentials/api` for `AccountId`, `ProviderId`, `VaultError`, `CredentialStore`) is 100% pure, adds zero allowlist entries, and keeps `interface -> deep_module` at **0** workspace-wide! Plan for Option (1) in Green steps below!

## Affected packages

- [`tddy-credential-sync`](../../../packages/tddy-credential-sync/) (adds `api/` subpackage)
- [`tddy-credentials`](../../../packages/tddy-credentials/) (adds `api/` subpackage for pure identity/store contract types `AccountId`, `ProviderId` so `tddy-credential-sync/api` has zero `deep_module` deps!)
- [`tddy-accounts`](../../../packages/tddy-accounts/) (switches `//packages/tddy-credential-sync` → `//packages/tddy-credential-sync/api`)
- [`tddy-fs`](../../../packages/tddy-fs/) (`testing::production_code_in` scans `api/` alongside `src/`)
- Bazel & tooling layer: `docs/dev/guides/flat-dependencies.md`, `tools/flat-dependencies/{BUILD.bazel,crates.json,allowlist.json,guard.py,guard_test.py,api_diamond_wiring_test.rs}`, `bazel/{rust.bzl,python_test.bzl}`, `bazel/acceptance/flat-dependencies-policy.txt`, `scripts/flat-dependencies-check.sh`, `AGENTS.md`, `.agents/skills/migration-to-bazel/SKILL.md`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-24-flat-dependencies-policy.md`](../../ft/build/1-WIP/PRD-2026-12-24-flat-dependencies-policy.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) · [`docs/dev/guides/bazel.md`](../guides/bazel.md)
- Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Adopt a flat-dependency architecture policy modelled on `tinker-studio` across all 136 Rust workspace crates in `tddy-coder`, add Cargo+Bazel `:api` subpackage support to `bazel/rust.bzl`, prove the mechanism on a real workspace crate pair (`tddy-credentials/api` → `tddy-credential-sync/api` → `tddy-accounts` + diamond wiring), and ship the host-only Bazel guard (`tools/flat-dependencies/guard.py` + `scripts/flat-dependencies-check.sh` beside `scripts/bazel-acceptance.sh`) so every subsequent PR — starting with `#1340`–`#1348` — is mechanically prevented from adding implementation-to-implementation edges, growing packages past 10,000 lines, or adding allowlist entries.

## Responsibility

- `docs/dev/guides/flat-dependencies.md`: complete policy specification (5 classes, allowed-edge matrix, per-target rule, Cargo+Bazel `:api` subpackage layout & `mod _api_dispatch` pattern, 10k-line caps, shrink-only allowlist, guard usage, changeset planning rule)
- `tools/flat-dependencies/crates.json`: classification of all 136 workspace crates + 10 explicit per-target overrides
- `tools/flat-dependencies/allowlist.json`: shrink-only baseline allowlist of pre-existing edge violations and 16 legacy >10,000-line package ceilings
- `bazel/rust.bzl`: `tddy_rust_api(...)`, `tddy_rust_crate(has_api = True, bin_deps = [...])`, `api-cargo-files` wiring, and `_drop_upgraded_apis` (`E0464` prevention when `dev_deps`/`bin_deps` upgrades an `:api` dep to the impl)
- `bazel/python_test.bzl`: zero-external-dep Starlark `python_test` rule for Bazel 9
- `tools/flat-dependencies/guard.py`, `guard_test.py`, `BUILD.bazel`, `api_diamond_wiring_test.rs`: Python 3.9+ stdlib guard reading `bazel query --output=streamed_jsonproto`, complete unit/acceptance test suite, and diamond wiring proof test
- `scripts/flat-dependencies-check.sh`: host-only guard runner beside `scripts/bazel-acceptance.sh` (clean env, nix-free `PATH`, `--nohome_rc`)
- `bazel/acceptance/flat-dependencies-policy.txt`: acceptance list
- Real-crate proof: `packages/tddy-credentials/api/`, `packages/tddy-credential-sync/api/`, `packages/tddy-accounts` consuming `//packages/tddy-credential-sync/api`, plus `packages/tddy-fs/src/testing.rs` scanning `api/` alongside `src/`
- `AGENTS.md` pointer to `docs/dev/guides/flat-dependencies.md` and `scripts/flat-dependencies-check.sh`
- `.agents/skills/migration-to-bazel/SKILL.md`: Lesson 68 (or next free after `#1354`/`#1355`)

## Boundaries

- **Standalone off `master`:** lands FIRST before `#1340`–`#1348` (`gh stack #1349`) rebase onto `master`; NOT registered in `gh stack #1349`
- Does not move any of the 18 `_OFF_BAZEL` crates onto Bazel (`#1340`–`#1348` own them)
- Does not add any CI workflow job (Bazel stays host-only; cargo stays the build of record)
- Does not add any external dependency to `MODULE.bazel`, `Cargo.toml`, or `Cargo.lock`
- Does not refactor or shrink the 16 legacy >10,000-line crates — freezes them at their current baseline ceilings

## Placement

**Streak:** standalone prerequisite for `#bazel-rust-3` (`#1340`–`#1348`)
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — touches Bazel, tooling, and proof Rust crates (`scripts/ci-web-only.ts` classifies as `full`)
**Why standalone:** lands first on `master` so all of `#1340`–`#1348` can rebase onto `master` and consume `tddy_rust_api`, `tddy_rust_crate(has_api, bin_deps)`, `crates.json`, `allowlist.json`, and `scripts/flat-dependencies-check.sh` without unstacking `gh stack #1349`.

## Dependencies

None — standalone PR off `master`.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| *(none)* | — | — | touch any `_OFF_BAZEL` crate of `#1340`–`#1348` |

## Draft PR contract

The first push of this PR (Commit 2 — never this PR's deliverable):

- Complete policy document (`docs/dev/guides/flat-dependencies.md`), 136-crate classification table (`tools/flat-dependencies/crates.json`), and baseline allowlist (`tools/flat-dependencies/allowlist.json`) for operator review
- Public API stub in `tools/flat-dependencies/guard.py` raising `NotImplementedError("TODO(flat-dependencies-policy): implement")`
- Fully implemented failing test suite `tools/flat-dependencies/guard_test.py` (12 fluent Given-When-Then tests covering classification completeness, every allowed/forbidden edge pair, intra-package per-target enforcement, stale allowlist detection, allowlist growth refusal, and 10,000-line prod/test caps) wired via `tools/flat-dependencies/BUILD.bazel` + `bazel/python_test.bzl`
- Failing runner `scripts/flat-dependencies-check.sh` and failing acceptance list `bazel/acceptance/flat-dependencies-policy.txt` (red on `guard_test`, missing `//packages/tddy-credentials/api:api`, `//packages/tddy-credential-sync/api:api`, and `//tools/flat-dependencies:api_diamond_wiring_test`)
- **STOP at Step 6e** for operator acceptance-test review before `/green`!

## Green wave

**Wave:** 0 (prerequisite — standalone off `master`, lands before `#1340`–`#1348` rebase onto `master`)
**Greenable independently:** yes — depends on nothing unmerged on `master`
**Concurrent with:** standalone off `master`
**Blocks:** `#1340`–`#1348` (`gh stack #1349`), which rebase onto `master` after this PR merges

## State A (current state at `origin/master` `aeca289a4`)

- 118/136 Rust workspace crates build and test under Bazel; 18 remain `_OFF_BAZEL` (`#1340`–`#1348`).
- `bazel/rust.bzl` has `tddy_rust_crate` with no `:api` subpackage macro, no `has_api`, no `bin_deps`, and no `_drop_upgraded_apis`.
- No flat-dependency policy, crate classification table, allowlist, or `bazel query` guard exists.
- Across all 136 crates, 373 pre-existing production edges violate the flat-dependency rule (282 live on Bazel, 91 on `_OFF_BAZEL` crates) and 16 packages exceed 10,000 production or 10,000 test lines.
- `packages/tddy-fs/src/testing.rs::production_code_in` walks only `crate_dir/src`.

## State B (target state when green)

- `docs/dev/guides/flat-dependencies.md` published and linked from `AGENTS.md`.
- `tools/flat-dependencies/crates.json` classifies all 136 crates + 10 target overrides; `tools/flat-dependencies/allowlist.json` holds the verified shrink-only baseline (372 edges after cutting `tddy-accounts -> tddy-credential-sync`, 16 frozen >10k ceilings).
- `bazel/rust.bzl` provides `tddy_rust_api`, `tddy_rust_crate(has_api = True, bin_deps = [...])`, `api-cargo-files`, and `_drop_upgraded_apis`.
- `packages/tddy-credentials/api/` (`AccountId`, `ProviderId`) and `packages/tddy-credential-sync/api/` (`AccountSyncSummary`, `PeerTransport`, wire value types, `TransportError`) prove `:api` end-to-end with `tddy-accounts` depending only on `//packages/tddy-credential-sync/api` and `//tools/flat-dependencies:api_diamond_wiring_test` proving diamond type unification.
- `packages/tddy-fs/src/testing.rs::production_code_in` scans `api/` alongside `src/` (pinned by a unit test in `tddy-fs`).
- `tools/flat-dependencies/guard.py` passes all 12 tests in `//tools/flat-dependencies:guard_test`, and `scripts/flat-dependencies-check.sh` passes exit 0 over the live workspace graph.
- `.agents/skills/migration-to-bazel/SKILL.md` records Lesson 68 (or next free after `#1354`/`#1355`).

## Green steps

1. **Implement `bazel/rust.bzl` `:api` support:** add `tddy_rust_api(...)`, `has_api = False`, `bin_deps = []`, `api-cargo-files` wiring into `<name>-cargo-files` and `package_files`, and `_drop_upgraded_apis` (handling `select()` safely and preventing `E0464` on `-unit`, `test-*`, `nonhermetic-test-*`, and `bin-*` targets).
2. **Extend `tddy-fs` `fs_port` scanner:** update `packages/tddy-fs/src/testing.rs::production_code_in` to walk `crate_dir/api` alongside `crate_dir/src` and add a unit test in `tddy-fs` proving direct disk I/O inside `api/` is caught.
3. **Prove `:api` on real crates (`tddy-credentials/api` → `tddy-credential-sync/api` → `tddy-accounts`):**
   - Split `packages/tddy-credentials/api/` (`AccountId`, `ProviderId`) with `tddy_rust_api(crate_name = "tddy_credentials", crates = ["serde"])` and wire `mod _api_dispatch` in `packages/tddy-credentials/src/lib.rs` (re-exporting at root for existing callers).
   - Split `packages/tddy-credential-sync/api/` (`AccountSyncSummary`, `PeerTransport`, `PeerId`, `RecordKey`, `PeerAdvertisement`, `SignedAdvertisement`, `WrappedRecords`, `Ack`, `TransportError`) with `tddy_rust_api(crate_name = "tddy_credential_sync", crates = ["serde", "thiserror"], deps = ["//packages/tddy-credentials/api"])` — zero `deep_module` deps!
   - Update `packages/tddy-accounts` (`BUILD.bazel` → `//packages/tddy-credential-sync/api`, 3 imports → `tddy_credential_sync::api::AccountSyncSummary`).
   - Add `tools/flat-dependencies/api_diamond_wiring_test.rs` + `rust_test(name = "api_diamond_wiring_test")` proving diamond link & trait/type unification across `//packages/tddy-credential-sync` and `//packages/tddy-accounts`.
4. **Implement `tools/flat-dependencies/guard.py`:** Python 3.9+ stdlib only; parse `streamed_jsonproto`, classify every target (respecting `target_overrides`, `api` targets → `interface`, `rust_test` → `testonly`, `*-build-script`/`*-build-script_` → `build_script`), verify 100% crate coverage against `Cargo.toml`, check all edges against the class matrix and `allowlist.json`, verify `_OFF_BAZEL` allowlist entries against `Cargo.toml`, reject stale allowlist entries, check `--base-allowlist` shrink-only diff when supplied, and verify production/test line counts against the 10,000-line default and `size_caps` ceilings (rejecting stale ceilings once a crate drops ≤ 10,000).
5. **Verify `guard_test` and live runner:** run `scripts/bazel-acceptance.sh bazel/acceptance/flat-dependencies-policy.txt` and `scripts/flat-dependencies-check.sh` (both exit 0). Re-check `allowlist.json` has zero stale entries.
6. **Run negative controls:**
   - Plant `crate::crypto::hmac_sha256` inside `packages/tddy-credential-sync/api/summary.rs` → verify `bazel build //packages/tddy-credential-sync/api` fails with `E0433`; restore.
   - Plant `std::fs::read("x")` inside `packages/tddy-credential-sync/api/summary.rs` → verify `//packages/tddy-credential-sync:test-fs_port` fails naming `api/summary.rs`; restore.
   - Plant a temporary forbidden edge or stale allowlist entry → verify `scripts/flat-dependencies-check.sh` exits non-zero; restore.
7. **Update `AGENTS.md` and `migration-to-bazel` skill:** add concise `AGENTS.md` pointer to `docs/dev/guides/flat-dependencies.md` and `scripts/flat-dependencies-check.sh`; add Lesson 68 (verify next free number against `origin/master` first!) to `.agents/skills/migration-to-bazel/SKILL.md`.
8. **Run Bazel regression + scoped Cargo gates:** run `scripts/bazel-acceptance.sh --all`, scoped `cargo clippy -p tddy-fs -p tddy-credentials -p tddy-credential-sync -p tddy-accounts -- -D warnings`, `cargo fmt --all --check`, and `./test -p tddy-fs -p tddy-credentials -p tddy-credential-sync -p tddy-accounts`.
9. **Wrap & mark ready:** `/validate-changes` → `/pr-wrap`, verify CI green (including Cargo clippy `-D warnings` and all Rust shards).

## Acceptance tests (red contract)

- `tools/flat-dependencies/guard_test.py` (`//tools/flat-dependencies:guard_test`, 12 tests):
  1. `test_rejects_unclassified_workspace_crate`
  2. `test_allows_deep_module_depending_on_api_and_library`
  3. `test_rejects_unallowlisted_deep_module_to_deep_module_edge`
  4. `test_rejects_intra_package_deep_module_to_deep_module_edge`
  5. `test_allows_intra_package_wiring_binary_override`
  6. `test_rejects_interface_depending_on_deep_module`
  7. `test_rejects_library_depending_on_deep_module`
  8. `test_rejects_production_depending_on_testonly`
  9. `test_allows_baseline_allowlisted_edge_and_rejects_stale_allowlist_entry`
  10. `test_rejects_new_allowlist_entry_against_base_allowlist`
  11. `test_rejects_package_exceeding_10000_prod_or_test_lines`
  12. `test_rejects_grandfathered_package_growing_or_stale_size_cap`
- `bazel/acceptance/flat-dependencies-policy.txt` (checked with `scripts/bazel-acceptance.sh`)
- `scripts/flat-dependencies-check.sh` (live workspace `bazel query --output=streamed_jsonproto` check)

## TODO

- [x] Record initial discovery (`2026-12-24-flat-dependencies-policy-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation (`PRD-2026-12-24-flat-dependencies-policy.md`)
- [x] Create changeset (this document)
- [x] Create failing acceptance tests (`tools/flat-dependencies/guard_test.py`, `scripts/flat-dependencies-check.sh`, `bazel/acceptance/flat-dependencies-policy.txt`)
- [x] Run acceptance tests (verify they fail — `guard_test`: 12/13 errors on `NotImplementedError`; `flat-dependencies-check.sh`: exit 3; `bazel-acceptance.sh`: exit 1 on missing `:api` targets and `api_diamond_wiring_test`)
- [ ] USER REVIEW — acceptance tests (Step 6e — STOP HERE; awaiting operator review)
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code (Green steps 1–8)
- [ ] Update documentation with progress
- [ ] Run `scripts/bazel-acceptance.sh bazel/acceptance/flat-dependencies-policy.txt`, `scripts/flat-dependencies-check.sh`, `scripts/bazel-acceptance.sh --all`, and scoped cargo gates — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Final wrap & mark ready (/pr-wrap)
