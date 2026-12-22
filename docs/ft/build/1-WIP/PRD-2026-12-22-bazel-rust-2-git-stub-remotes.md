# PRD: Bazel for the Rust crates, streak 2 — local-path remotes in the stub git — remote, push, fetch, clone, ls-remote

**Date**: 2026-12-22
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-2 11/19`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

Adds local-path remotes to `tddy-git-stub`: `remote add`, `push` (with `-u` upstream tracking), `fetch`, `clone`, `ls-remote`, between two stub repositories on disk (bare or not). `ssh://`, `https://` and any other URL scheme stay refused. Ten tests that build an origin and push to it come back. In cargo too: the tests marked for this node move to the stub, and the SSH exec fixture's "remote" commands run the stub.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` put 55 crates on Bazel; this streak takes the crates behind `tddy-service` and the
tests streak 1 left out, one cause per PR.

## Proposed changes

**Changing:** `tddy-git-stub`, `tddy-git`, `tddy-session-worktree`, `tddy-subagent-worktree` — their excluded tests run under Bazel.

**Staying the same:** production behaviour (`git` when `TDDY_GIT_BIN` is unset), `flake.nix`, `./dev`.

## Impact analysis

- **Technical:** Bazel files (and the named Rust changes); a Bazel-only diff runs the full cargo CI
  (`ci-web-only.ts` fails closed), which is the proof nothing in cargo broke.
- **Users / developers:** none unless they run Bazel.

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-22-bazel-rust-2-git-stub-remotes.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-remotes.txt` exits 0 on this host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0
- [ ] Every test left out is recorded in a `docs/dev/todo/` file with the cause it failed for
- [ ] The PR's CI run is green with every cargo test on the stub or marked for a later node
