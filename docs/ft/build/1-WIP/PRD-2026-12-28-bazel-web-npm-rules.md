# Build, type-check and test react-commons with Bazel, npm packages included - PRD

**Date**: 2026-12-28
**PRD Type**: Technical Improvement
**Streak:** `#bazel-web` 1/7

## Affected Features

- **Primary Feature**: [Bazel build](../bazel.md)

## Summary

Bazel fetches npm packages by checksum, type-checks `tddy-react-commons` into declarations and runs its unit tests with a pinned bun. A new check runs that on CI. Hosts that cannot reach the public npm registry set one line.

## Background

Nothing web is known to Bazel. `web.yml` is switched off, so no check runs a web unit test.

## Proposed Changes

- `MODULE.bazel`: `aspect_rules_js` 3.6.1, `aspect_rules_ts` 3.10.1, TypeScript 5.9.3, bun 1.3.11 by checksum; `common --repo_env=DO_NOT_TRACK=1` in `.bazelrc`
- `pnpm-lock.yaml`, `pnpm-workspace.yaml` (public registry; no package may run install scripts), `scripts/web-install-scripts.json` (each package that has one, and how it is covered) and `scripts/web-lockfile.ts write|check`, which derives the lock from `bun.lock`
- `scripts/bazel-host-registry.sh`: writes the host's override from `~/.npmrc` into `~/.config/bazel/tddy.bazelrc`, which `~/.bazelrc` imports and `scripts/bazel-run.sh` passes on
- `bazel/web.bzl`: `tddy_web_package` → `:types`, `:code`, `:unit`; every target tagged `web`
- `packages/tddy-react-commons/BUILD.bazel`
- `.github/workflows/bazel-web.yml`, a workflow of its own for the job group `Web tests`: its own jobs, concurrency group and cache keys (master's results, plus one set per PR that a failed run saves too)
- Rust jobs leave `web` targets out (`scripts/bazel-changed.ts`, `bazel-lint.sh`, `bazel-test.sh`)

**What stays the same**

- the other packages (library-packages)
- Cypress (component-tests), the bundles (app-bundle, storybook-bundle)
- `bun install`, which developers and the Vite dev servers keep

## Requirements

1. Generate the lock and prove it names bun's versions; `check` runs in `Generated code`
2. Make the registry a per-host override: rewrite plus `block registry.npmjs.org`, so an unreachable private registry fails and never falls back
3. Refuse to write an override when `~/.npmrc` names no registry or the public one; keep other downloader lines the host has
4. Generate Bazel's copy of `package.json` with a `types` entry per export
5. Run bun tests with the package's own `bunfig.toml`, plus `scripts/test-each.ts`
6. Keep web targets off the Rust shards, and Rust targets off the web job
7. List every npm package with an install script (discovery, Exploration 4); `check` fails for one that is not listed
8. Give the web job a fixed number of runners, so it cannot crowd out the Rust shards under the account's limit of 20 jobs
9. Measure: job time cold and warm, cache size with and without the unpacked npm packages

## Acceptance Criteria

- [x] the pnpm lock names the versions bun.lock names
- [x] a changed bun.lock makes the check fail and says how to write the lock
- [x] the lock holds no registry address
- [x] the registry in ~/.npmrc becomes the host's override
- [x] running it twice changes nothing
- [x] every worktree of the host has it, in a plain bazel and in the repository's scripts
- [x] an override also blocks the public registry, so nothing falls back to it
- [x] a host without a private registry is told so and nothing is written
- [x] the crates redirect a host already has is kept
- [x] Bazel never reports usage to the vendor of the rules
- [x] no npm package may run a script when it is installed
- [x] a package that gains an install script cannot enter the lock until it is listed
- [x] web tests run in a workflow of their own and use no Rust job, cache key or concurrency group
- [x] a Rust job runs no web target
- [x] the web job restores master's results and saves its own, also when it fails
- [x] `:types` holds declarations and no code
- [x] `:unit` runs all 29 test files

## Success

`bazel test //packages/tddy-react-commons:unit` works on any host; `Web tests` runs it on CI.
