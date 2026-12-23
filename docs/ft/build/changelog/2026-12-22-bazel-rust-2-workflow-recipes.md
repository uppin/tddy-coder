# 2026-12-22 — Bazel builds tddy-workflow-recipes

`tddy-workflow-recipes` builds and tests under Bazel, with 46 test targets. Its build script rewrites the committed `generated/` files, which a Bazel action cannot do, so Bazel does not run it:
the generator is now a function (`build/generate.rs`) that `build.rs` calls as before, and a test calls it into a temporary directory and compares the result with the committed files, under
cargo and Bazel alike. The crates that waited for it come back: `tddy-service`'s unit tests and `tddy-tui-testkit`'s `virtual_tui`. None of the planned exclusions was needed. Cargo, nix, `./test` and CI are unchanged.
