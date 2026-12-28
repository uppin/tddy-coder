# 2026-12-28 — Bazel says which changed files are Rust

- A changed file that Rust targets read selects them, whatever it is called: a prompt compiled in with `include_str!`,
  a `.proto`, a fixture, the `install` script. CI looked only at the sources before, and skipped the Rust tests of a
  pull request whose files were all `.md`.
- The three Rust checks no longer read the gate's `mode`, which goes by file names. A pull request that changes only
  documentation now starts the compile job, which asks Bazel and stops.
