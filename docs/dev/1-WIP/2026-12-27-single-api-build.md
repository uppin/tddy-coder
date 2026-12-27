# Changeset: an interface has one form (`#bazel-only-rust` 16/16)

**Date**: 2026-12-27
**Status**: 🚧 In progress
**Type**: Refactor
**Complexity**: 3/5 — 36 source files in 19 crates, mechanical, no behaviour change
**Snapshot mode:** full

## Summary

While cargo and Bazel both built this repository, a crate with an `api/` directory had two forms of its
interface: under cargo a module of the crate (`#[path = "../api/mod.rs"] pub mod api;`), under Bazel the
crate `tddy_<module>_api`. A `cfg` flag that only `.bazelrc` sets, `tddy_bazel_api`, chose between them,
in the crate and in each consumer. Cargo builds nothing here since 15/16, so the cargo form is dead code.

## Responsibility

- Every `cfg(tddy_bazel_api)` / `cfg(not(tddy_bazel_api))` pair becomes its Bazel form alone.
- `#![allow(unexpected_cfgs)]` leaves every file: the warning now names a leftover.
- The flag leaves `.bazelrc`; its lint canary goes with it.
- `flat-dependencies.md`, `bazel.md` and the comments beside the pairs describe the one form.

## Boundaries

- No type moves between a crate and its `:api`; no public path changes for Bazel consumers.
- The rows of the flat-dependencies `MAY_STAY` lock do not change.
- `Cargo.toml` files stay as they are: Bazel reads the third-party crates from them.
- History (`docs/dev/changesets/`, `docs/dev/archive/`) stays as written.

## Placement

**Unit:** after 15/16 (`feature/bazel-only-rust/drop-cargo`), whose branch it is cut from; its pull request
goes to `master` once 15/16 has merged.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| 15/16 drop-cargo | no check, script or workflow builds Rust with cargo | the cargo form can go without breaking a build | change any check |

## TODO

- [x] Failing test: `scripts/single-api-build.test.ts`, in CI's script tests
- [ ] The Rust files, one crate per commit
- [ ] `.bazelrc`, the lint canary, the guides
- [ ] Build, test and lint every crate touched
- [ ] Wrap the documents; close the backlog entry
- [ ] The whole workspace on CI

## Decisions

- **The dual-API lint canary goes, not another in its place.** It proved that the lint sees code behind the
  Bazel flag. There is no such code any more, and the other canaries cover each kind that is left.
