# 2026-12-28 — Bazel is the only thing that builds and tests the web packages

**Type:** Refactor

- `web.yml`, `scripts/web-ci.ts` and the command line of `scripts/web-affected.ts` are deleted, with their tests. The suites
  they ran are Bazel targets, run by the checks of `bazel-web.yml` and by `Web tests with Rust programs`.
- `scripts/web-workspace.ts` holds the graph of the web packages. The shard plan, the release selection and the build gate
  read it.
- No `package.json` has a script only CI ran (`*:ci`) or a `tddyCi` entry.
- `AGENTS.md` and `/fix-pr` name the Bazel targets and checks. `bun install` stays for the dev servers, the Storybook and a
  single Cypress spec, and in the CI jobs that need an npm program: the generated code and the two `.deb` packages.
- **The cache of the web checks loses master's entries under an old hash.** Their key holds a hash of `MODULE.bazel` and
  `.bazelversion`, so after a change of either the old entry of up to 720 MB was replaced by nothing. An entry of master
  is replaced by the newest one of the same system and shard (`scripts/bazel-cache.ts`).

One command tests a web package: `scripts/bazel-run.sh test //packages/<package>:unit`.
