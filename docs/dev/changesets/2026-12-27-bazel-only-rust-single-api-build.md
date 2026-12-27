# 2026-12-27 — An interface has one form (`#bazel-only-rust` 16/16)

**Type:** Architecture Change
**PR:** see the commit that added this file · **Branch:** `feature/bazel-only-rust/single-api-build`
**Snapshot mode:** full

## Summary

Bazel is the only build of this repository's Rust, so a crate's interface has one form: the crate
`tddy_<module>_api`, whose source is the crate's `api/` directory. The cargo form — `api/` compiled as a
module of the crate through `#[path = "../api/mod.rs"] pub mod api;` — is gone, with the `tddy_bazel_api`
`cfg` that chose between the two and the `#![allow(unexpected_cfgs)]` silences it needed.

## Technical changes

- In 36 files of 19 crates, every `cfg(tddy_bazel_api)` / `cfg(not(tddy_bazel_api))` pair keeps its Bazel
  form alone: the implementation crate imports the interface as `tddy_<module>_api::api` and re-exports it.
- `#![allow(unexpected_cfgs)]` left every Rust file.
- `.bazelrc` no longer passes `--cfg=tddy_bazel_api`; the `dual-api-code` lint canary, which proved the lint
  saw code behind that cfg, is gone with it.
- Guides: [flat-dependencies.md § How an `api/` is built](../guides/flat-dependencies.md#how-an-api-is-built),
  [bazel.md § Lint](../guides/bazel.md#lint).
- `#forcebuild` starts the VM tests only while their workflow is switched on.
- No public path changed, no type moved, no `BUILD.bazel` deps and no `Cargo.toml` changed.

## Backlog entries closed

- *Drop cargo after every build is on Bazel* (2026-12-26): every item in it is done — its last one,
  removing the dual-form dispatch and its cfg flag, is this change.

## Decisions

- The plan put the `pub use tddy_<module>_api::api;` re-export directly above the `pub use api::{…}` that
  reads from it; rustfmt sorts `use` items and wants it after the name re-exports, and the lint is the
  gate. The re-export stands in rustfmt's sorted position, adjacent to them.
- The crate-root headers of the ten `api/lib.rs` files also described the two builds; they were corrected
  with the comments beside the pairs, beyond the two the plan named, so no doc of this change still speaks
  of a cargo build.
- The standing documents that still described cargo as a second build were corrected here: `bazel.md`,
  `testing.md` and `packages/tddy-screenshare/docs/client-and-bridge.md`.
- **The VM checks are switched off for now** (operator, 2026-12-27), so that they stop taking runners. The
  workflow is disabled in GitHub, not edited. `#forcebuild` dispatched it last and would fail on it, so it
  asks for the workflow's state first and says when it leaves it out. Taking the line out was the
  alternative; it would have to come back with the workflow. The backlog holds the way back:
  [`2026-12-27-the-vm-checks-are-switched-off.md`](../todo/2026-12-27-the-vm-checks-are-switched-off.md).

## Not proven when this was written

The whole-workspace Bazel run is CI's: every crate touched was built, linted and tested on this host
(scoped), and the script tests ran, but macOS, arm64 and the workflow behaviour are read from the PR's
checks once it is built.
