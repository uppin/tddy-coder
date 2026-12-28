# 2026-12-28 — The web tests that start Rust programs take them from the same Bazel build

**Type:** Feature

- The Cypress component specs of `tddy-livekit-rpc-web` and the test of `tddy-rust-typescript-tests` are Bazel targets with
  their programs as inputs: `examples/echo_server`, `tddy-coder` and the dashboard bundle. They carry the tag `web-rust`,
  which the checks of `bazel-web.yml` leave out. `scripts/bazel-web-rust.sh` runs them.
- The check `Web tests with Rust programs` (`release-e2e.yml`) runs them with the programs `Release build` of the same run
  built. `scripts/release-scope.ts` starts it when either side changes: a program, one of the two packages, the dashboard, or
  a web package they depend on.
- The check builds no Rust. `scripts/bazel-prebuilt.sh` reads Bazel's execution log: a program that ran and was no cache hit
  fails the check, unless it is one of the listed kinds of web work. `E2E tests` uses the same script and allows none, where
  it read Bazel's summary line before.
- `tddy_web_package` takes `source_dirs`, `unit_paths` and `unit_tags`; `tddy_component_tests` takes `data`,
  `env` and `tags`.
- The LiveKit server is the pinned one of `.config/livekit-server.image`. Each echo server and its client have a room and
  identities of their own, so runs can share a server.
- `tddy-rust-typescript-tests` is type-checked, with bun's own types. The guard of the web packages reads it from a list in
  `tools/web-dependencies/BUILD.bazel`, beside the one in the root `BUILD.bazel`: a change of the root file makes CI
  build every Rust target.
- The 60 s timeout of `startEchoServer` did not come back in 20 runs: the task took 207 ms at most. Its cause is not proven,
  and the backlog entry keeps what is open.

Resolved backlog entries: *Web checks do not run when the Rust binaries they exec change* (2026-11-07), *`Web tests` run
LiveKit from the floating `:master` tag* (2026-10-18), *tddy-rust-typescript-tests does not typecheck* (2026-11-07).
