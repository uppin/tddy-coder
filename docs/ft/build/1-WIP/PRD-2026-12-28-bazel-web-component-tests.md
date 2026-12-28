# Run the Cypress component tests with Bazel on runners of their own - PRD

**Date**: 2026-12-28
**PRD Type**: Technical Improvement
**Streak:** `#bazel-web` 4/7

## Affected Features

- **Primary Feature**: [Bazel build](../bazel.md)

## Summary

Every Cypress component suite is a Bazel test. `Web tests` becomes a cluster of shards that reuse results: an unchanged package's specs do not run again.

## Background

About 450 component specs exist and no check runs them.

## Proposed Changes

- `aspect_rules_cypress` 0.8.0 and Cypress 14.5.4 by checksum
- `tddy_component_tests` in `bazel/web.bzl`, one target per package, split into groups
- component tests of the packages that need no Rust binary
- the shards of `Web tests`, in the web workflow of npm-rules and under its job cap; the old job leaves `web.yml`

**What stays the same**

- livekit-rpc-web's specs (rust-backed-tests)
- Storybook and end-to-end specs, which no check runs today
- spec content, beyond what a sandbox needs

## Requirements

1. Find out whether a package can use 14.5.4 (the version in the lock) with the checksums given by hand; the rules list up to 14.5.2
2. Give each run its own profile folder and port; no network
3. Share the two drivers session-web takes from terminal-web as a test-only target
4. Choose group size by measurement: a run pays Vite and Electron once per group
5. Deal groups to shards by the time they took last
6. Count results: the number of tests must equal what `web.yml` ran

## Acceptance Criteria

- [ ] every component spec belongs to exactly one test target
- [ ] a spec that needs a Rust binary is not in the plain cluster
- [ ] web shards run on runners of their own
- [ ] a shard reuses master's results and its own earlier ones
- [ ] a failed shard still saves the results it has
- [ ] every component suite passes 20 runs in a row

## Success

They run on every PR that reaches them, with the caching rules of the Rust tests.
