# Bazel builds the dashboard bundle the desktop app and the releases ship - PRD

**Date**: 2026-12-28
**PRD Type**: Technical Improvement
**Streak:** `#bazel-web` 3/7

## Affected Features

- **Primary Feature**: [Bazel build](../bazel.md)

## Summary

`//packages/tddy-web:dist` is built by Bazel. The desktop app depends on it directly, and releases take it from the same build as the Rust binaries.

## Background

bun builds the bundle, a job passes it on as an artifact, and Bazel refuses to build the production app without it.

## Proposed Changes

- `tddy_web_bundle` in `bazel/web.bzl` and `//packages/tddy-web:dist`
- the desktop app's dependency on it; the marker for a checkout without a bundle goes away
- `release-e2e.yml`: the job `web-bundle` and its artifact become a Bazel target of `Release build`
- `./release --desktop`, `./web-dev --headless` and `publish.sh`, where they build the bundle
- the job `Web build` in `bazel-web.yml`; the old one leaves `web.yml`

**What stays the same**

- the Vite dev servers of `./web-dev` and `./desktop-dev`
- Storybook (storybook-bundle)
- what the bundle contains

## Requirements

1. Run `vite build` as one action with declared inputs, the React compiler on as today
2. Compare the bundle with the one bun builds: same files, same size within 1%
3. Make it the same in two builds, so jobs can share it
4. Point `src-tauri` at the target and delete the filegroup's compatibility switch
5. Give the Bazel runs that do not go through `bazel-run.sh` the host's registry setting (`tddy-code-restructuring`, `flat-dependencies-check.sh`): from here on a Rust target can need npm packages
6. Take `bun install` and the artifact out of the release run where nothing else needs them

## Acceptance Criteria

- [ ] the desktop app depends on the bundle target
- [ ] a web change is a change to the desktop app
- [ ] the release builds the bundle in the job that builds the binaries
- [ ] no release job installs npm packages to build the bundle
- [ ] `//packages/tddy-web:dist` holds `index.html` and its assets
- [ ] two builds give the same files

## Success

One build graph from TypeScript to the shipped app.
