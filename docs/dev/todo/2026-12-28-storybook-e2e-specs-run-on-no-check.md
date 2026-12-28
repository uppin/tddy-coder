# 2026-12-28 — The Storybook's end-to-end specs run on no check

CI builds the static Storybook (`//packages/tddy-storybook:static`, check `Web build`) and checks that it holds every
story file. It runs no spec against it: five specs of `packages/tddy-web/cypress/e2e/` visit its `iframe.html`, and they
run only by hand (`bun run cypress:e2e`, which builds the Storybook with bun).

## What they need on Bazel

A test target that has:

- **The built Storybook** as `data` (`//packages/tddy-storybook:static`).
- **A server** for that directory on a free port, started and stopped by the test's driver, and its address in
  `CYPRESS_BASE_URL`. `bun run cypress:e2e` uses `bun x http-server`, which no Bazel target has.
- **Cypress and the browser** of the component tests (`bazel/web-component-driver.mjs`), run with `--e2e`.
- **The e2e half of `packages/tddy-web/cypress.config.ts`** and `cypress/support/`, with what they import.
  `setupNodeEvents` starts LiveKit for every run (`cypress/support/livekitDockerTestkit.ts`: Docker, or the server
  `LIVEKIT_TESTKIT_WS_URL` names), also for the four specs that use none. A target for those four needs a config that
  starts none, or a server.
- **For `terminal-concurrent-sessions.cy.ts`** only: that LiveKit server and the `tddy-demo` binary, taken from the same
  build. It belongs with the tests that need a LiveKit server and Rust programs.
- The code of `tddy-terminal-web`, `tddy-web` and the packages the specs import, at test scope.

## The specs

| Spec | Needs beside the Storybook |
|---|---|
| `storybook.cy.ts` | nothing |
| `terminal-stories.cy.ts` | nothing (a WebGL context for xterm.js) |
| `terminal-scroll-modes-stories.cy.ts` | the same |
| `terminal-view-cap-stories.cy.ts` | the same |
| `terminal-concurrent-sessions.cy.ts` | LiveKit, `tddy-demo` |
