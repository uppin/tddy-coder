# 2026-12-27 — CI compiles the changed Rust code once, then tests and lints it in two jobs

- **Operator decision.** `Compile changed Rust code` compiles everything the lint and the tests need: our libraries,
  third-party crates and macros (`bazel/lint_prerequisites.bzl`), and no program. It leaves all of it in the Actions
  cache. `Test changed Rust code` and `Lint changed Rust code` start from that, at the same time, on a runner each.
- `Rust build`, `Rust tests` and `Rust lint` are real checks again: each is the result of one of those jobs. A test
  that does not compile turns the last two red. The placeholders are gone, and the two jobs that are off under those
  names have other names.
- A crate is selected whole when its production code changed, a test alone when only it changed, and everything when
  the module, the flags, `bazel/`, the root manifests or the lint changed. Crates that depend on a changed one are not
  selected.
- End-to-end tests, now tagged `e2e`, and tests that need something of the host are linted, neither
  linked nor run. A link error in a program that no test starts is not seen.
- The program of a test is deleted once the test is done (`--discard-tested`): together they take about
  73 GB.
- The test job deletes tools from the runner image, only when everything is selected. The jobs install only
  `pkg-config` and `zsh`.
- `scripts/bazel-results-cache.ts` is the HTTP cache on the runner that fills the entry and serves it. The entry is for
  its own run only (#1447 lets later runs start from it).
- `scripts/bazel-lint.sh` has `--canaries` instead of `--targets-from`.
