# Changeset: Bazel builds the dashboard bundle the desktop app and the releases ship

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — Vite under Bazel, the desktop target, release jobs and three root scripts
**Snapshot mode:** full
**Streak:** `#bazel-web` 3/7
**PR:** [#1524](https://github.com/uppin/tddy-coder/pull/1524), `build(web,desktop): Bazel builds the dashboard bundle the desktop app and the releases ship (#bazel-web 3/7)`

## Initial Discovery

[2026-12-28-bazel-web-app-bundle-initial-discovery.md](./2026-12-28-bazel-web-app-bundle-initial-discovery.md)

## Affected Packages

- **tddy-web**
- **tddy-desktop**

## Related Feature Documentation

- [PRD-2026-12-28-bazel-web-app-bundle.md](../../ft/build/1-WIP/PRD-2026-12-28-bazel-web-app-bundle.md)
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
- [ ] `scripts/run-ci-script-checks.sh script-tests` and `generated-code` pass
- [ ] Measured runner cost and time in the PR's `## Decisions`
- [ ] Wrap documentation

## Summary

`//packages/tddy-web:dist` is built by Bazel. The desktop app depends on it directly, and releases take it from the same build as the Rust binaries.

## Background

Bazel builds all Rust since 2026-12-27. The operator asked for the web packages to follow, with Aspect's rules, so that Rust and web are one build. The web checks have been switched off since the same day.

## Responsibility

This PR owns:

- `tddy_web_bundle` in `bazel/web.bzl` and `//packages/tddy-web:dist`
- the desktop app's dependency on it; the marker for a checkout without a bundle goes away
- `release-e2e.yml`: the job `web-bundle` and its artifact become a Bazel target of `Release build`
- `./release --desktop`, `./web-dev --headless` and `publish.sh`, where they build the bundle
- the job `Web build` in `bazel-web.yml`; the old one leaves `web.yml`

## Boundaries

This PR does not touch:

- the Vite dev servers of `./web-dev` and `./desktop-dev`
- Storybook (storybook-bundle)
- what the bundle contains

## Placement

**Streak:** `#bazel-web` — n3 of 7
**Unit:** stack `npm-rules` — position 3 of 7 (n1 · n2 · **n3** · n4 · n5 · n6 · n7)
**Base:** `feature/bazel-web/library-packages`
**Snapshot mode:** full — the PR changes Bazel files, which the web-only allowlist does not cover
**Why stacked:** it uses what n1 npm-rules (#1521), n2 library-packages (#1522) deliver

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 npm-rules (#1521) | npm packages and the macro file | Vite and its plugins come from it (behaviour) | change the lockfile |
| n2 library-packages (#1522) | `:code` of every package | the bundle is made from it (behaviour) | change a package's targets |

## Draft PR contract

The first push carries the surface under *Responsibility* and the failing tests under *Acceptance Tests*. The same PR then implements it; it must not merge in that state.

## Green wave

**Wave:** 3 of 5
**Greenable independently:** no — it needs n1 npm-rules (#1521), n2 library-packages (#1522) to deliver
**Concurrent with:** n4 component-tests
**Blocks:** n5 rust-backed-tests, n6 storybook-bundle, n7 retire-bun-checks

The streak's dependency edges (all behaviour needs):

    n1 npm-rules (#1521) ⇒ n2, n3, n4
    n2 library-packages (#1522) ⇒ n3, n4, n5, n6
    n3 app-bundle ⇒ n5, n6, n7
    n4 component-tests ⇒ n5, n7
    n5 rust-backed-tests ⇒ n7
    n6 storybook-bundle ⇒ n7

## Prerequisites

### ✅ RESOLVED HERE — [2026-11-07-desktop-check-does-not-follow-the-tddy-web-bundle.md](../todo/2026-11-07-desktop-check-does-not-follow-the-tddy-web-bundle.md)

The app depends on the bundle target, so a web change rebuilds and checks it.

## Scope

- [x] Run `vite build` as one action with declared inputs, the React compiler on as today
- [x] Compare the bundle with the one bun builds: same files, same size within 1%
- [x] Make it the same in two builds, so jobs can share it
- [x] Point `src-tauri` at the target and delete the filegroup's compatibility switch
- [x] Take `bun install` and the artifact out of the release run where nothing else needs them
- [x] Every acceptance test passes
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

bun builds the bundle, a job passes it on as an artifact, and Bazel refuses to build the production app without it.

### State B (Target)

One build graph from TypeScript to the shipped app.

### Delta (What's Changing)

See *Responsibility*.

## Implementation Milestones

1. [x] Run `vite build` as one action with declared inputs, the React compiler on as today
2. [x] Compare the bundle with the one bun builds: same files, same size within 1%
3. [x] Make it the same in two builds, so jobs can share it
4. [x] Point `src-tauri` at the target and delete the filegroup's compatibility switch
6. [x] Take `bun install` and the artifact out of the release run where nothing else needs them

## Testing Plan

**Test level:** data tests over the workflows, lists and generated files, and scripts run against stand-ins; the real builds run on the PR's own checks. Local runs are scoped to one package.

## Acceptance Tests

`scripts/web-bundle.test.ts`

- the desktop app depends on the bundle target
- a web change is a change to the desktop app
- the release builds the bundle in the job that builds the binaries
- no release job installs npm packages to build the bundle

`Bazel`

- `//packages/tddy-web:dist` holds `index.html` and its assets
- two builds give the same files

## Decisions & Trade-offs

- **Vite stays the bundler.** Changing it would change what ships.
- **One bundle action, not one per package.** Vite reads the whole graph; splitting it saves nothing.
- **The build id plugin is passed by the driver, not added to vite.config.ts.** The dev servers and
  Cypress keep the config they have; a `bun run build` keeps its timestamp build id
  (`buildId.ts` and `gen-build-id.mjs` stay), and the Bazel build serves the hashed one.
- **Vite works in the staged tree, and the driver dedupes what the links share.** The bundle action's
  sandbox holds only its declared inputs, so Tailwind's scan of the stylesheet sees exactly the
  sources the action declares — never whatever else the output tree holds. A package two web packages
  both link resolves once: the driver reads the links, keeps the names with one target, and hands
  them to Vite's `resolve.dedupe`; a name with two targets stays alone, because the two packages want
  two versions of it.
- **Vite reads the packages' tsconfig.json, and the config stays inside the staged tree.** Vite
  compiles every TypeScript file with the options of the nearest tsconfig.json (the class-field
  semantics among them), so `:code` carries it; and the driver gives Vite a copy of the config inside
  the staged tree, because Vite resolves the config to its real place in the output tree and the
  aliases in it would otherwise pull the sources they name from outside — bundling
  `tddy-rpc-web`, `debug` and `ms` a second time, beside the copies the node_modules links bring in.
- **`Web build` moved from web.yml to the Bazel web check.** One bundle, one builder; the shards that
  need a bundle for their fixtures keep the checkout build (`bun scripts/web-ci.ts build`).
