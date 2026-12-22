# PRD: Bazel for the Rust crates, streak 2 — merges, rebases and stashes in the stub git; no test runs real git

**Date**: 2026-12-22
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-2 16/19`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

The last capability of `tddy-git-stub`: `merge` (fast-forward, `--no-ff`, a 3-way content merge with git's conflict markers, `--abort`), `rebase` (`--onto`, stop on conflict, `--abort`/`--continue`), `stash`. With it the stub covers every git call our tests make: the transitional `host_git_until` marker is deleted and a strict guard keeps any test, cargo or Bazel, from reaching real git. Production code still runs `git` when `TDDY_GIT_BIN` is unset.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` put 55 crates on Bazel; this streak takes the crates behind `tddy-service` and the
tests streak 1 left out, one cause per PR.

## Proposed changes

**Changing:** `tddy-git-stub` (merge family), `tddy-testing-commons` (marker removed, strict guard), the tests that carried the marker.

**Staying the same:** production behaviour (`git` when `TDDY_GIT_BIN` is unset), `flake.nix`, `./dev`.

## Impact analysis

- **Technical:** Bazel files (and the named Rust changes); a Bazel-only diff runs the full cargo CI
  (`ci-web-only.ts` fails closed), which is the proof nothing in cargo broke.
- **Users / developers:** none unless they run Bazel.

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-22-bazel-rust-2-git-stub-merge.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-merge.txt` and `--all` exit 0 on this host with no nix on `PATH`
- [ ] No `host_git_until` remains; the strict guard passes
- [ ] The PR's CI run is green with every cargo test on the stub
