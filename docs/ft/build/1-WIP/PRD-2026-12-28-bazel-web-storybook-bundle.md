# Bazel builds the static Storybook - PRD

**Date**: 2026-12-28
**PRD Type**: Technical Improvement
**Streak:** `#bazel-web` 6/7

## Affected Features

- **Primary Feature**: [Bazel build](../bazel.md)

## Summary

`//packages/tddy-storybook:static` builds the Storybook from the packages' code. `Storybook build` runs as part of `Web build`.

## Background

`storybook.yml` is switched off; a broken story is found by hand.

## Proposed Changes

- `//packages/tddy-storybook:static` and its story inputs
- `storybook.yml` goes away; its job becomes a target of `Web build`

**What stays the same**

- Storybook end-to-end specs: no check runs them today, and a backlog entry will say what they need
- the dev server `bun run storybook`

## Requirements

1. Declare stories as inputs of the wiring package only
2. Turn Storybook's own usage reporting off in the action
3. Check that every story file is in the bundle's index

## Acceptance Criteria

- [x] every story file is in the static Storybook
- [x] building it reports nothing to the vendor
- [x] a story change rebuilds only the Storybook

## Success

A story that does not build fails `Web build`.
