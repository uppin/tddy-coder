# PRD: Flat-Dependency Policy, `:api` Subpackages, and Bazel Architecture Guard

**Date**: 2026-12-24
**PRD type**: Feature (development build & architecture infrastructure)
**Status**: Draft — standalone prerequisite PR off `master` (lands before `#1340`–`#1348` rebase)

## Affected features

- Repository build and architecture governance (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo ([`docs/ft/build/bazel.md`](../bazel.md)).
- No product feature behaviour changes; `cargo` remains the build of record and CI runs no Bazel job.

## Summary

Adopt the flat-dependency policy of `tinker-studio` for `tddy-coder`, adapted to this repository and checked on developer hosts by a Bazel test beside `scripts/bazel-acceptance.sh`:

1. **The operator's two rules:** no package has over 10,000 lines of production code or of tests; a target that implements something depends on API targets and libraries, never on another implementation — per Bazel target, inside a package and between the parts of a crate too. Only a wiring node joins implementations.
2. **Classes:** library or contract (leaf), library for tests, interface (any target named `api`, or a crate `tddy-<module>-interface`), deep module, wiring node, and wiring node (tests only). The class comes from the package and from the name `api`; there are no per-target overrides.
3. **Tests follow the rule:** a deep module's tests use libraries, contracts, interfaces, libraries for tests and its own fakes; a test that needs a real second module lives in a tests-only wiring package.
4. **Cargo + Bazel compatible `:api`:** a crate's contract lives in `packages/<crate>/api/`, a Bazel target of its own (`//packages/<crate>/api`) and a module of the single Cargo package, with the same `<crate>::api::…` paths in both builds. Interfaces hold no logic.
5. **Allowlist that only shrinks:** numbered `P` (production) and `T` (test-only) rows of deep → deep edges in `tools/flat-dependencies/allowlist.json`, locked by `MAY_STAY` in the guard test; a new row or a reused number fails; rows of crates still off Bazel wait for the PR that brings them.
6. **Size, depth and metrics:** the size rule with ground-softening and sweep treatments and parts of a crate (`whole`, tests-only parts); the depth target (one deep implementation per chain, 5 hops, 2 library hops); a metrics baseline recorded in each PR that changes the graph.
7. **Planning rules 1–11** and corrections that need a reason.

## Background

As `tddy-coder` grew to 137 Rust workspace crates and moved onto Bazel (`#bazel-rust`, `#bazel-rust-2`, `#bazel-rust-3`), Bazel target graphs made implementation-to-implementation coupling directly observable and enforceable per target. Without an automated guard, deep modules accumulate direct dependencies on other deep modules (597 production and 70 test-only edges between packages, measured with the source's rules and the operator's 2026-12-25 reclassifications, after split PR 2 deleted 4 stale test-only rows) and packages grow past maintainable size (11 packages over 10,000 lines). Two pre-landing split PRs off `master` cut the 15 edges no row may hold (`#1359` merged; `#1358`'s 12 land before `#1357`); landing this policy next lets the remaining `#bazel-rust-3` PRs (`#1340`–`#1348`) carve out `:api` subpackages as each crate moves onto Bazel and shrink the baseline allowlist on every PR.

## Proposed changes

**Adding / Changing:**
- `docs/dev/guides/flat-dependencies.md` — the policy, faithful to tinker-studio: classes, the rule per target, `:api` subpackages, size with its treatments and parts of a crate, depth target, allowlist and its lock, corrections, metrics, planning rules 1–11.
- `tools/flat-dependencies/crates.json` — the class of all 137 workspace crates, by path.
- `tools/flat-dependencies/allowlist.json` — 597 `P` and 70 `T` numbered rows, locked by `MAY_STAY` in `guard_test.py`.
- `tools/flat-dependencies/guard.py`, `guard_test.py`, `lines.py`, `lines_test.py`, `BUILD.bazel`, `api_diamond_wiring_test.rs` — the guard ported from tinker-studio, over the root `genquery` `//:flat_dependency_rules`, the line counter, and the diamond-wiring test.
- `bazel/rust.bzl` (`tddy_rust_api`, `tddy_rust_crate(has_api = True, testonly = True)`, `_drop_upgraded_apis`) and `bazel/python_test.bzl` (zero-external-dep Starlark test rule for Bazel 9).
- `scripts/flat-dependencies-check.sh` — runs the guard and line tests nix-free beside `scripts/bazel-acceptance.sh`, and lists the packages over or near the limit.
- `bazel/acceptance/flat-dependencies-policy.txt` — acceptance list.
- Proof on one real crate pair: `packages/tddy-credential-sync/api/` (`tddy_rust_api`) + `packages/tddy-accounts` switched onto `//packages/tddy-credential-sync/api`, plus `packages/tddy-fs/src/testing.rs` extended to scan `api/` alongside `src/`.
- `AGENTS.md` pointer and `.agents/skills/migration-to-bazel/SKILL.md` lesson (reserved #68, next free after `#1354` = 66 and `#1355` = 67).

**Staying the same:**
- Zero new `Cargo.toml` files, zero `Cargo.lock` changes, zero `MODULE.bazel` external dependencies, zero CI workflow changes, and zero changes to `flake.nix`, `./test`, `./dev`, or `.cargo/config.toml`.

## Impact analysis

- **Technical:** Bazel build/guard tooling plus minimal Cargo-neutral Rust adaptations in `tddy-credential-sync`, `tddy-accounts`, and `tddy-fs`. Cargo CI validates that Cargo compilation, clippy `-D warnings`, and tests remain 100% green.
- **Users / developers:** Contributors follow the planning rule in changesets and run `scripts/flat-dependencies-check.sh` beside `scripts/bazel-acceptance.sh` on developer hosts.

## Implementation plan

See the changeset `docs/dev/changesets/2026-12-24-flat-dependencies-policy.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/flat-dependencies-policy.txt` exits 0 on a developer host with no nix on `PATH` (runs `//tools/flat-dependencies:guard_test`, `//packages/tddy-credential-sync/api:api`, `//packages/tddy-credential-sync:all`, `//packages/tddy-accounts:all`, and `//tools/flat-dependencies:api_diamond_wiring_test`)
- [ ] `scripts/flat-dependencies-check.sh` exits 0: every crate has one class, no forbidden edge stands without a row, no row is stale, the allowlist equals `MAY_STAY`, and no edge that no row may hold remains on Bazel
- [ ] Negative controls pass: (a) referencing `crate::crypto::hmac_sha256` inside `packages/tddy-credential-sync/api/` fails `bazel build //packages/tddy-credential-sync/api`; (b) planting a forbidden edge, a new row, a reused row number or a stale row fails `guard_test`; (c) planting `std::fs::read("x")` in `packages/tddy-credential-sync/api/` fails `//packages/tddy-credential-sync:test-fs_port`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0 (no earlier list regressed)
- [ ] Cargo CI (`Rust lint` including `cargo clippy -- -D warnings`, all Rust test shards) is green with zero `unexpected_cfgs` warnings and zero `Cargo.toml` changes
