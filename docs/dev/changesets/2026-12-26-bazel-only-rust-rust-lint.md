# 2026-12-26 — Lint every Rust target with clippy and rustfmt through Bazel

**Type:** Architecture

- `scripts/bazel-lint.sh` and the `lint` and `format` configs of `.bazelrc`; the `Bazel lint` job of `bazel.yml`,
  counted by the `Bazel` check. `tools/lint-canary` proves on each run that the lint can fail.
- A lint without `--output_groups=clippy_checks` runs no clippy and succeeds; that is how an unused import passed a
  Bazel clippy run (#1376). A canary and a script test now cover it.
- `tddy-index-daemon`, `tddy-session-driver` and `tddy-sandbox-app` have a unit-test target for their binary, and
  `tddy-workflow-recipes` one for `build.rs`, so the lint reads that code.
- `tests/fixtures/**` is no longer in the sources of test targets.
- `ServerChoice::Configured` holds its `LaunchSpec` boxed (`tddy-zed-extensions`).
- Guide: [bazel.md § Lint](../guides/bazel.md#lint). Left for drop-cargo:
  [todo](../todo/2026-12-26-drop-cargo-takes-over-the-rust-lint.md).
