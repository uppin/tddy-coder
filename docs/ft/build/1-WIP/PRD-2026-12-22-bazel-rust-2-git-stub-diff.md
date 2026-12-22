# PRD: Bazel for the Rust crates, streak 2 — diffs, patches, ignore rules and history queries in the stub git

**Date**: 2026-12-22
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-2 13/19`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

The fourth capability of `tddy-git-stub`: `diff` (`--cached`, `--numstat`, `--name-status`, `--name-only`, `--binary`, `-z`, `--no-renames`), `apply` (`--3way`), `check-ignore --stdin -z` with `.gitignore` semantics and `GIT_CEILING_DIRECTORIES`, `rev-list` (`--count`, `--left-right`, `--first-parent`, `--no-walk`, `-n`), `merge-base` (`--is-ancestor`). The nine tests of the session/subagent worktree crates and `tddy-sandbox` that diff, pull ranges or match ignore rules come back. In cargo too: the tests marked for this node move to the stub.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` put 55 crates on Bazel; this streak takes the crates behind `tddy-service` and the
tests streak 1 left out, one cause per PR.

## Proposed changes

**Changing:** `tddy-git-stub`, `tddy-session-worktree`, `tddy-subagent-worktree`, `tddy-sandbox` — their excluded tests run under Bazel.

**Staying the same:** production behaviour (`git` when `TDDY_GIT_BIN` is unset), `flake.nix`, `./dev`.

## Impact analysis

- **Technical:** Bazel files (and the named Rust changes); a Bazel-only diff runs the full cargo CI
  (`ci-web-only.ts` fails closed), which is the proof nothing in cargo broke.
- **Users / developers:** none unless they run Bazel.

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-22-bazel-rust-2-git-stub-diff.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-diff.txt` exits 0 on this host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0
- [ ] Every test left out is recorded in a `docs/dev/todo/` file with the cause it failed for
- [ ] The PR's CI run is green with every cargo test on the stub or marked for a later node
