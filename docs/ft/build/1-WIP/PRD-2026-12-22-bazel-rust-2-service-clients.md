# PRD: Bazel for the Rust crates, streak 2 — build github, discovery, work-queue and the other service-client crates with Bazel

**Date**: 2026-12-22
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-2 7/19`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

The thirteen crates whose only off-Bazel dependency was `tddy-service` or each other: layer 2 (`accounts`, `build-docker`, `build-rust`, `build-typescript`, `github`, `projects`, `remote-git-repo`, `session-sync`, `tui-testkit`), layer 3 (`github-inbox`, `session-tool-client`), layer 4 (`discovery`, `work-queue`).

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` put 55 crates on Bazel; this streak takes the crates behind `tddy-service` and the
tests streak 1 left out, one cause per PR.

## Proposed changes

**Changing:** `tddy-accounts`, `tddy-build-docker`, `tddy-build-rust`, `tddy-build-typescript`, `tddy-github`, `tddy-projects`, `tddy-remote-git-repo`, `tddy-session-sync`, `tddy-tui-testkit`, `tddy-github-inbox`, `tddy-session-tool-client`, `tddy-discovery`, `tddy-work-queue` — gain Bazel targets (library / binary + test targets).

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, CI workflows, and the crates'
Rust sources except where the changeset's Responsibility names a Bazel-required change (each kept cargo-green).

## Impact analysis

- **Technical:** Bazel files (and the named Rust changes); a Bazel-only diff runs the full cargo CI
  (`ci-web-only.ts` fails closed), which is the proof nothing in cargo broke.
- **Users / developers:** none unless they run Bazel.

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-22-bazel-rust-2-service-clients.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/service-clients.txt` exits 0 on this host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0
- [ ] Every test left out is recorded in a `docs/dev/todo/` file with the cause it failed for
- [ ] The PR's cargo CI is green
