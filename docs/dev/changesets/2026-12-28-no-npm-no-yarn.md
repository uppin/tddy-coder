# 2026-12-28 — bun is the only package manager the repository calls

- The seven places that called `npm` or `npx` use bun: three scripts of `packages/tddy-web/package.json`,
  `run-cypress-serve.sh`, `run-auth-e2e.mjs`, `serve_term.sh`, and `scripts/run-ci-script-checks.sh`.
- `scripts/run-ci-script-checks.sh` downloads bun with `curl` and runs it only when its hash is the pinned one. bun
  resolves the other tools into a lock first. The script refuses a package that does not come from the private registry
  or whose hash `bun.lock` does not name, and installs after that check.
- `scripts/no-npm-no-yarn.test.ts` fails on a new call of `npm`, `npx`, `yarn` or `corepack`
  ([ci.md § Generated code](../guides/ci.md#generated-code)).
