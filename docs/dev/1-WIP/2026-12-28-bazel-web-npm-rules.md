# Changeset: Build, type-check and test react-commons with Bazel, npm packages included

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — new rules and lockfile, a host setup script, a workflow; two registries
**Snapshot mode:** full
**Streak:** `#bazel-web` 1/7
**PR:** [#1521](https://github.com/uppin/tddy-coder/pull/1521), `build(web): build, type-check and test react-commons with Bazel, npm packages included (#bazel-web 1/7)`

## Initial Discovery

[2026-12-28-bazel-web-npm-rules-initial-discovery.md](./2026-12-28-bazel-web-npm-rules-initial-discovery.md)

## Affected Packages

- **tddy-react-commons**
- **tddy-code-restructuring** (runs Bazel itself)

## Related Feature Documentation

- [PRD-2026-12-28-bazel-web-npm-rules.md](../../ft/build/1-WIP/PRD-2026-12-28-bazel-web-npm-rules.md)
- [build/bazel.md](../../ft/build/bazel.md)

## TODO

- [x] Record initial discovery
- [x] Create/update PRD documentation
- [x] Create changeset
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [x] Implement production code making tests pass
- [x] `scripts/run-ci-script-checks.sh script-tests` and `generated-code` pass
- [ ] Measured runner cost and time in the PR's `## Decisions`
- [ ] Wrap documentation

## Summary

Bazel fetches npm packages by checksum, type-checks `tddy-react-commons` into declarations and runs its unit tests with a pinned bun. A new check runs that on CI. Hosts that cannot reach the public npm registry set one line.

## Background

Bazel builds all Rust since 2026-12-27. The operator asked for the web packages to follow, with Aspect's rules, so that Rust and web are one build. The web checks have been switched off since the same day.

## Responsibility

This PR owns:

- `MODULE.bazel`: `aspect_rules_js` 3.6.1, `aspect_rules_ts` 3.10.1, TypeScript 5.9.3, bun 1.3.11 by checksum; `common --repo_env=DO_NOT_TRACK=1` in `.bazelrc`
- `pnpm-lock.yaml`, `pnpm-workspace.yaml` (public registry; no package may run install scripts), `scripts/web-install-scripts.json` (each package that has one, and how it is covered) and `scripts/web-lockfile.ts write|check`, which derives the lock from `bun.lock`
- `scripts/bazel-host-registry.sh`: writes the host's override from `~/.npmrc` into `~/.config/bazel/tddy.bazelrc`, which `~/.bazelrc` imports for a plain `bazel`, and which every caller that passes `--nohome_rc` names with `--bazelrc=` when it exists: `scripts/bazel-run.sh` (`scripts/flat-dependencies-check.sh` now goes through it) and `tddy-code-restructuring`
- `bazel/web.bzl`: `tddy_web_package` → `:types`, `:code`, `:unit`; every target tagged `web`
- `packages/tddy-react-commons/BUILD.bazel`
- `.github/workflows/bazel-web.yml`, a workflow of its own for the job group `Web tests`: its own jobs, concurrency group and cache keys (master's results, plus one set per PR that a failed run saves too)
- Rust jobs leave `web` targets out (`scripts/bazel-changed.ts`, `bazel-lint.sh`, `bazel-test.sh`)

## Boundaries

This PR does not touch:

- the other packages (library-packages)
- Cypress (component-tests), the bundles (app-bundle, storybook-bundle)
- `bun install`, which developers and the Vite dev servers keep

## Placement

**Streak:** `#bazel-web` — n1 of 7
**Unit:** stack `npm-rules` — position 1 of 7 (**n1** · n2 · n3 · n4 · n5 · n6 · n7)
**Base:** `master`
**Snapshot mode:** full — the PR changes Bazel files, which the web-only allowlist does not cover
**Why stacked:** every other node uses its rules

## Dependencies

None: this is the bottom of the stack.

## Draft PR contract

The first push carries the surface under *Responsibility* and the failing tests under *Acceptance Tests*. The same PR then implements it; it must not merge in that state.

## Green wave

**Wave:** 1 of 5
**Greenable independently:** yes — it depends on no other node
**Concurrent with:** none
**Blocks:** n2 library-packages, n3 app-bundle, n4 component-tests

The streak's dependency edges (all behaviour needs):

    n1 npm-rules (#1521) ⇒ n2, n3, n4
    n2 library-packages ⇒ n3, n4, n5, n6
    n3 app-bundle ⇒ n5, n6, n7
    n4 component-tests ⇒ n5, n7
    n5 rust-backed-tests ⇒ n7
    n6 storybook-bundle ⇒ n7

## Scope

- [x] Generate the lock and prove it names bun's versions; `check` runs in `Generated code`
- [x] Make the registry a per-host override: rewrite plus `block registry.npmjs.org`, so an unreachable private registry fails and never falls back
- [x] Refuse to write an override when `~/.npmrc` names no registry or the public one; keep other downloader lines the host has
- [x] Generate Bazel's copy of `package.json` with a `types` entry per export
- [x] Run bun tests with the package's own `bunfig.toml`, plus `scripts/test-each.ts`
- [x] Keep web targets off the Rust shards, and Rust targets off the web job
- [x] List every npm package with an install script (discovery, Exploration 4); `write` refuses one that is not listed, and nothing enters the lock without it
- [x] Give the web job a fixed number of runners, so it cannot crowd out the Rust shards under the account's limit of 20 jobs
- [ ] Measure: job time cold and warm, cache size with and without the unpacked npm packages
- [x] Every acceptance test passes
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

Nothing web is known to Bazel. `web.yml` is switched off, so no check runs a web unit test.

### State B (Target)

`bazel test //packages/tddy-react-commons:unit` works on any host; `Web tests` runs it on CI.

### Delta (What's Changing)

See *Responsibility*.

## Implementation Milestones

1. [ ] Generate the lock and prove it names bun's versions; `check` runs in `Generated code`
2. [ ] Make the registry a per-host override: rewrite plus `block registry.npmjs.org`, so an unreachable private registry fails and never falls back
3. [ ] Refuse to write an override when `~/.npmrc` names no registry or the public one; keep other downloader lines the host has
4. [ ] Generate Bazel's copy of `package.json` with a `types` entry per export
5. [ ] Run bun tests with the package's own `bunfig.toml`, plus `scripts/test-each.ts`
6. [ ] Keep web targets off the Rust shards, and Rust targets off the web job
7. [ ] List every npm package with an install script (discovery, Exploration 4); `write` refuses one that is not listed, and nothing enters the lock without it
8. [ ] Give the web job a fixed number of runners, so it cannot crowd out the Rust shards under the account's limit of 20 jobs
9. [ ] Measure: job time cold and warm, cache size with and without the unpacked npm packages

## Testing Plan

**Test level:** data tests over the workflows, lists and generated files, and scripts run against stand-ins; the real builds run on the PR's own checks. Local runs are scoped to one package.

## Acceptance Tests

`scripts/web-lockfile.test.ts`

- the pnpm lock names the versions bun.lock names
- a changed bun.lock makes the check fail and says how to write the lock
- the lock holds no registry address

`scripts/bazel-host-registry.test.ts`

- the registry in ~/.npmrc becomes the host's override
- running it twice changes nothing
- every worktree of the host has it, in a plain bazel and in the repository's scripts
- the crates redirect of the worktree it is set up in is kept
- a host without the setting runs the scripts as today
- no script starts Bazel by itself
- an override also blocks the public registry, so nothing falls back to it
- a host without a private registry is told so and nothing is written
- the crates redirect a host already has is kept

`packages/tddy-code-restructuring/tests/bazel_host_settings.rs`

- a run of Bazel names the host's settings when they exist, and nothing when they do not

`scripts/bazel-web.test.ts`

- Bazel never reports usage to the vendor of the rules
- no npm package may run a script when it is installed
- a package that gains an install script fails the check until it is listed
- web tests run in a workflow of their own and use no Rust job, cache key or concurrency group
- a Rust job runs no web target
- the web job restores master's results and saves its own, also when it fails

`packages/tddy-react-commons (Bazel)`

- `:types` holds declarations and no code
- `:unit` runs all 29 test files

## Decisions & Trade-offs

- **Registry:** public by default, pinned by checksum. A host that cannot reach it runs `scripts/bazel-host-registry.sh` once; there is no fallback. The setting is a file in the home directory, so every worktree has it. It cannot be in `~/.bazelrc` alone: the repository's scripts and `tddy-code-restructuring` pass `--nohome_rc`, which ignores that file and what it imports, so they name the setting themselves. `bazel_cache_gc.sh` only stops a server, downloads nothing and stays as it is.
- **One source for versions:** `bun.lock` stays the source because `bun install` stays for development; the pnpm lock is derived and checked. The alternative, moving everyone to pnpm, changes every dev script for no gain in the build.
- **Vendor reporting is off** in the repository, not left to each host.
- **bun test stays the test runner.** Aspect's own runner is Node's; the suites use `bun:test`.
- **Install scripts:** cypress is a Bazel download with a checksum; esbuild and buf run without theirs; tesseract.js only prints a message; msw has nothing to copy; geckodriver and edgedriver belong to the desktop WebdriverIO suite, which stays on `bun install`.
- **Web tests are a workflow of their own, on the same GitHub-hosted runners (operator, 2026-12-28).** There is no dedicated runner pool. The workflow shares no job, cache key or queue with the Rust checks, and it holds at most 6 of the account's 20 concurrent jobs; a test checks that cap. The alternative was a pool of runners only for web, which was declined.
