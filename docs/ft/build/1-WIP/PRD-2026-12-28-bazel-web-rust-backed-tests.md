# The web tests that start Rust programs take them from the same Bazel build - PRD

**Date**: 2026-12-28
**PRD Type**: Technical Improvement
**Streak:** `#bazel-web` 5/7

## Affected Features

- **Primary Feature**: [Bazel build](../bazel.md)

## Summary

livekit-rpc-web's specs and `tddy-rust-typescript-tests` depend on `echo_server`, `tddy-coder` and the bundle as Bazel targets. A Rust change that reaches them runs them.

## Background

The three suites run nowhere, and a Rust change could never trigger them.

## Proposed Changes

- the test targets of livekit-rpc-web's specs and of `tddy-rust-typescript-tests`
- their programs as inputs, instead of `TDDY_WORKSPACE_BIN_DIR`
- LiveKit from the pinned image, started by `scripts/bazel-livekit.sh`
- `@types/bun` for `tddy-rust-typescript-tests` (already in the lock)

**What stays the same**

- the programs
- the e2e rigs of `E2E tests`
- LiveKit product behaviour

## Requirements

1. Decide where they run: they need Rust results, so they read the Rust cache and never compile Rust themselves
2. Pin LiveKit by reading `.config/livekit-server.image`
3. Explain the 60 s start timeout with 20 runs; fix it or narrow the entry
4. Take the exclusion out of the type check

## Acceptance Criteria

- [ ] a change to echo_server runs the LiveKit web specs
- [ ] a change to tddy-coder runs the TypeScript contract tests
- [ ] the LiveKit server is the pinned one
- [ ] the job compiles no Rust

## Success

They run when either side changes.
