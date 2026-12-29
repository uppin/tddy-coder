# 2026-12-28 — The two-window terminal spec of the Storybook runs on no check

`packages/tddy-web/cypress/e2e/terminal-concurrent-sessions.cy.ts` visits the built Storybook and runs only by hand
(`bun run cypress:e2e`, with a LiveKit server). The other Storybook specs run on CI, as
`//packages/tddy-web:storybook-specs` ([ci.md § Web checks](../guides/ci.md#web-checks)).

## What it still needs

- **A LiveKit server**, as the tests of `scripts/bazel-web-rust.sh` get one from `scripts/bazel-livekit.sh`.
- **The `tddy-demo` program**, taken from the same build. The `Release build` job builds the `release` and `dist` sets of
  `bazel/binaries.tsv` and `examples/echo_server`; `tddy-demo` is in the `fixtures` set only, so the check
  `Web tests with Rust programs` cannot use it without building Rust.
- **The `startTerminalServer` task** of `packages/tddy-web/cypress.config.ts`, which looks for the binary under
  `target/debug` or `TDDY_WORKSPACE_BIN_DIR`, in a config the target runs.
