# 2026-12-22 — `restructure`: `move_module_to_crate` leaves the origin wired to the moved code and writes a broken manifest

**Category:** Tooling gap
**Source:** `#bazel-rust` 12/12 (PR #1304, `feature/bazel-rust/testing-commons`), moving `sandbox_fixtures` and `sandbox_session_channel` out of `tddy-testing-commons`

## What happened

`restructure check --deep` passed on a plan of two `move_module_to_crate` operations (`reexport: none`, `name`
creating each crate) after a cold index of about 20 minutes, and `apply` moved both modules. The tree then did not
compile, and four things were corrected by hand (the engine's own gate named only the first):

1. **A truncated manifest.** The new crate's `Cargo.toml` copied a multi-line dependency
   (`tokio = { version = "1", features = [` over several lines) one line at a time and stopped after the first,
   leaving `unclosed array, expected ]`. The same file had no `description`.
2. **The origin kept a dependency on the destination.** Instead of re-pointing the callers it found
   (`reexport: none`), it wrote `pub use tddy_sandbox_fixtures::sandbox_fixtures::{…}` into `tddy-testing-commons`'
   `lib.rs` and a dependency on the new crate in its manifest: a re-export shim the plan asked not to have.
3. **The origin kept the dependencies the module needed.** `tddy-service`, `tddy-sandbox-runner` and
   `tddy-sandbox-darwin` stayed in `tddy-testing-commons/Cargo.toml` although nothing there used them any more,
   which was the whole point of the move.
4. **Callers in other crates were not re-pointed**, because they reached the module through the origin's
   `pub use` (`tddy_testing_commons::process_is_alive`) or its module path; sixteen files in six crates and their
   `[dev-dependencies]` were edited by script. The module also stayed nested (`tddy_sandbox_fixtures::sandbox_fixtures::`)
   rather than becoming the new crate's root.

## What would close it

In the restructure engine (`tddy-code-restructuring`), `move_module_to_crate`: copy a dependency entry whole (parse the manifest, do not copy
lines); with `reexport: none`, re-point callers through a `pub use` chain to the destination and add the
destination as a dependency of each calling crate in the table where it named the origin; remove from the origin's
manifest the dependencies only the moved files used; offer `to_root` so the moved module becomes the new crate's
`lib.rs`. The tree would then compile after the move without hand edits.
