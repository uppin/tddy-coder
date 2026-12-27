# 2026-12-27 — CI builds the changed Rust code, then tests and lints it at the same time

- **Operator decision.** One job on one runner, `Changed Rust code`, builds the libraries that the lint and the tests
  both use first, then runs the tests and the lint in one Bazel command, which reuses them and links the programs.
- `Rust build`, `Rust tests` and `Rust lint` are real checks again: each is one result of that job. `Rust build`
  stands for the libraries: a test or a program that does not compile turns the other two red. The placeholders are gone, and the two jobs that are off under those names have other names.
- A crate is selected whole when its production code changed, a test alone when only it changed, and everything when
  the module, the flags, `bazel/`, the root manifests or the lint changed. Crates that depend on a changed one are not
  selected.
- End-to-end tests, now tagged `e2e`, and tests that need something of the host are linted, neither
  linked nor run. A link error in a program that no test starts is not seen.
- The job deletes tools from the runner image only when everything is selected, and installs only `pkg-config` and
  `zsh`.
- A push to `master` keeps the compiled third-party crates on GitHub, one entry per state of the dependencies and the
  Bazel setup. Our own targets are tagged `no-remote-cache-upload`, so none of their results are in it. No run reads
  it yet.
- `scripts/bazel-lint.sh` has `--canaries` instead of `--targets-from`.
