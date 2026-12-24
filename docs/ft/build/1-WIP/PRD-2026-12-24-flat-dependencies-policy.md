# PRD: Flat-Dependency Policy, `:api` Subpackages, and Bazel Architecture Guard

**Date**: 2026-12-24
**PRD type**: Feature (development build & architecture infrastructure)
**Status**: Draft — standalone prerequisite PR off `master` (lands before `#1340`–`#1348` rebase)

## Affected features

- Repository build and architecture governance (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo ([`docs/ft/build/bazel.md`](../bazel.md)).
- No product feature behaviour changes; `cargo` remains the build of record and CI runs no Bazel job.

## Summary

Adopt a flat-dependency architectural policy for `tddy-coder`, modelled on `tinker-studio`, enforced on developer hosts by a Bazel-backed guard beside `scripts/bazel-acceptance.sh`:

1. **Five target/crate classes:** `library` (leaf / pure contract), `testonly` (library or fixture for tests), `interface` (any Bazel target named `api`), `deep_module` (implementation), and `wiring` (composition root joining implementations).
2. **Flat-dependency rule (per Bazel target, including intra-package):** an implementation target (`deep_module`) depends only on `library` targets and other modules' `:api` targets — never on another implementation or a `wiring` node. Only a `wiring` node joins implementations. Interfaces (`:api`) hold only port traits, value types, events, and errors — with no logic.
3. **Cargo + Bazel compatible `:api` subpackages:** a crate's contract lives in `packages/<crate>/api/` with its own `BUILD.bazel` (`tddy_rust_api`), compiled by Bazel as a separate target (`//packages/<crate>/api:api`) and by Cargo as a plain module (`api`) of the single existing Cargo package — with zero extra `Cargo.toml` files and identical `<crate>::api::...` paths in both builds.
4. **Complete classification & shrink-only baseline allowlist:** every one of the 136 workspace crates is classified in `tools/flat-dependencies/crates.json` (plus explicit target overrides), and pre-existing violations plus legacy >10,000-line ceilings live in `tools/flat-dependencies/allowlist.json`, which may **only shrink** (adding entries is forbidden; stale entries fail the guard).
5. **10,000-line package size budget:** no package exceeds 10,000 production lines or 10,000 test lines (legacy over-budget crates carry frozen shrink-only ceilings in the allowlist).
6. **Planning rule & `AGENTS.md` pointer:** every changeset states the class of every crate it touches and the edges it adds, confirming zero new implementation-to-implementation edges and zero new allowlist entries.

## Background

As `tddy-coder` grew to 136 Rust workspace crates and moved onto Bazel (`#bazel-rust`, `#bazel-rust-2`, `#bazel-rust-3`), Bazel target graphs made implementation-to-implementation coupling directly observable and enforceable per target. Without an automated guard, deep modules accumulate direct dependencies on other deep modules (373 pre-existing edges across the workspace) and packages grow past maintainable size (16 legacy packages over 10,000 lines). Landing this policy standalone on `master` first lets the remaining `#bazel-rust-3` PRs (`#1340`–`#1348`) carve out `:api` subpackages as each crate moves onto Bazel and shrink the baseline allowlist on every PR.

## Proposed changes

**Adding / Changing:**
- `docs/dev/guides/flat-dependencies.md` — policy guide, class matrix, Cargo+Bazel `:api` subpackage pattern, 10k-line caps, shrink-only allowlist, and changeset planning rule.
- `tools/flat-dependencies/crates.json` — classification of all 136 workspace crates + 10 per-target overrides.
- `tools/flat-dependencies/allowlist.json` — shrink-only baseline allowlist (372 edge violations after proving `:api` on `tddy-credential-sync`, plus 16 frozen >10k ceilings).
- `tools/flat-dependencies/guard.py`, `guard_test.py`, `BUILD.bazel`, `api_diamond_wiring_test.rs` — Python 3.9+ stdlib guard, unit/acceptance tests, and diamond-wiring test.
- `bazel/rust.bzl` (`tddy_rust_api`, `tddy_rust_crate(has_api = True, bin_deps = [...])`, `_drop_upgraded_apis`) and `bazel/python_test.bzl` (zero-external-dep Starlark test rule for Bazel 9).
- `scripts/flat-dependencies-check.sh` — host-only guard runner beside `scripts/bazel-acceptance.sh` running `bazel query --output=streamed_jsonproto` into `guard.py`.
- `bazel/acceptance/flat-dependencies-policy.txt` — acceptance list.
- Proof on one real crate pair: `packages/tddy-credential-sync/api/` (`tddy_rust_api`) + `packages/tddy-accounts` switched onto `//packages/tddy-credential-sync/api`, plus `packages/tddy-fs/src/testing.rs` extended to scan `api/` alongside `src/`.
- `AGENTS.md` pointer and `.agents/skills/migration-to-bazel/SKILL.md` lesson (reserved #68, next free after `#1354` = 66 and `#1355` = 67).

**Staying the same:**
- Zero new `Cargo.toml` files, zero `Cargo.lock` changes, zero `MODULE.bazel` external dependencies, zero CI workflow changes, and zero changes to `flake.nix`, `./test`, `./dev`, or `.cargo/config.toml`.

## Impact analysis

- **Technical:** Bazel build/guard tooling plus minimal Cargo-neutral Rust adaptations in `tddy-credential-sync`, `tddy-accounts`, and `tddy-fs`. Cargo CI validates that Cargo compilation, clippy `-D warnings`, and tests remain 100% green.
- **Users / developers:** Contributors follow the planning rule in changesets and run `scripts/flat-dependencies-check.sh` beside `scripts/bazel-acceptance.sh` on developer hosts.

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-24-flat-dependencies-policy.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/flat-dependencies-policy.txt` exits 0 on a developer host with no nix on `PATH` (runs `//tools/flat-dependencies:guard_test`, `//packages/tddy-credential-sync/api:api`, `//packages/tddy-credential-sync:all`, `//packages/tddy-accounts:all`, and `//tools/flat-dependencies:api_diamond_wiring_test`)
- [ ] `scripts/flat-dependencies-check.sh` exits 0 over the live workspace `bazel query --output=streamed_jsonproto` graph, verifying all 136 crates are classified, zero unallowlisted edges exist, zero stale allowlist entries exist, and all 136 packages respect their production/test line caps
- [ ] Negative controls pass: (a) referencing `crate::crypto::hmac_sha256` inside `packages/tddy-credential-sync/api/` fails `bazel build //packages/tddy-credential-sync/api`; (b) planting a forbidden edge or stale allowlist entry fails `guard_test` and `scripts/flat-dependencies-check.sh`; (c) planting `std::fs::read("x")` in `packages/tddy-credential-sync/api/` fails `//packages/tddy-credential-sync:test-fs_port`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0 (no earlier list regressed)
- [ ] Cargo CI (`Rust lint` including `cargo clippy -- -D warnings`, all Rust test shards) is green with zero `unexpected_cfgs` warnings and zero `Cargo.toml` changes
