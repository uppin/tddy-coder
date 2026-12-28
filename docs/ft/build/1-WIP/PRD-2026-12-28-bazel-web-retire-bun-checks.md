# Bazel is the only thing that builds and tests the web packages - PRD

**Date**: 2026-12-28
**PRD Type**: Technical Improvement
**Streak:** `#bazel-web` 7/7

## Affected Features

- **Primary Feature**: [Bazel build](../bazel.md)

## Summary

The switched-off workflows, their sharding and change-detection scripts and the packages' CI scripts are deleted. `bun install` stays for development.

## Background

Two ways to build and test the web packages exist.

## Proposed Changes

- deleting what is left of `web.yml`, `scripts/web-ci.ts`, `scripts/web-affected.ts`, `web-lint-exclusions.json` and their tests
- the `*:ci` scripts and `tddyCi` in every `package.json`
- `AGENTS.md`, `ci.md`, `bazel.md`, `local-web-dev.md`: how to build and test web code

**What stays the same**

- `bun run` for the dev servers and for a single spec in a window
- making the new checks required: the operator decides

## Requirements

1. Prove each deleted check has a successor that ran green on master
2. Find users of the deleted scripts outside CI
3. Take `bun install` out of every job that no longer needs it

## Acceptance Criteria

- [ ] no workflow installs npm packages to build or test web code
- [ ] no script picks web packages by changed paths
- [ ] the guide names one command to test a web package

## Success

One.
