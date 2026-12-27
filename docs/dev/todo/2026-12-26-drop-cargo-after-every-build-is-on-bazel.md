# 2026-12-26 — Drop the dual API builds now that every Rust build is on Bazel

**Category:** Deferred from `#bazel-only-rust`
**Source:** `/plan-streak` for `#bazel-only-rust`, operator decision of 2026-12-26: "Cargo dropped and bazel the only thing that builds rust"

**What releases it:** 15/16 (`feature/bazel-only-rust/drop-cargo`) has merged: Bazel runs the required
`Rust tests` and `Rust lint` checks and the release build, and no workflow, action or script of the
repository builds Rust with cargo (`scripts/cargo-free.ts` is the guard). Cut 16/16 from `master` as
its own pull request.

## 16/16 `feature/bazel-only-rust/single-api-build`: drop the cargo half of the dual API builds

Title: `refactor(flat-deps): drop the cargo half of the dual API builds (#bazel-only-rust 16/16)`. Complexity 3 — 27 files in several crates, mechanical, no behaviour change.

**Today.** `mod _api_dispatch` and paired imports in 27 `.rs` files; `.bazelrc` sets the flag for every Rust target.

**Target.** Each file has the Bazel form only. The flag is gone, so an unknown-cfg warning would expose a leftover.

**Owns**

- removing every `cfg(tddy_bazel_api)` and `cfg(not(tddy_bazel_api))`
- removing the flag from `.bazelrc`
- the single-form pattern in `flat-dependencies.md`

**Does not touch**

- moving any type between a crate and its `:api`
- the `MAY_STAY` lock's rows

**Steps**

1. List the files again: the flat-dependencies stack keeps adding some.
2. Keep the Bazel branch and delete the other, one crate per commit.
3. Remove the flag and build and lint everything.
4. Rewrite the pattern in `flat-dependencies.md` and in the skill's lessons.

**Failing tests to write first**

- `scripts/single-api-build.test.ts`: no Rust source chooses between a cargo and a Bazel form of an API; Bazel sets no flag that names itself to Rust code; the flat-dependencies guide shows one form

**Accepted when**

- no source file mentions `tddy_bazel_api`
- no public path of any crate changes for its Bazel consumers

**Decisions**

- Its own node: 27 mechanical edits would bury drop-cargo's reviewable change.
