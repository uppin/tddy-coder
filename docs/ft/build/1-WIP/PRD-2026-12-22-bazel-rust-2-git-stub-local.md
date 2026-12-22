# PRD: Bazel for the Rust crates, streak 2 — run every test against a stub git — local repositories and worktrees

**Date**: 2026-12-22
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-2 8/19`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

`tddy-git-stub` is our own Rust binary implementing exactly the git CLI contract our code and tests use, over its own on-disk store, and failing loudly — exit 2, `tddy-git-stub: unsupported: git <argv>` — on any subcommand, flag, environment variable or URL outside it. It never runs real git. This first capability covers one repository and its worktrees: `init`, `config`, `add`, `commit`, `rev-parse`, `branch`, `checkout`, `switch`, `status`, `log`, `symbolic-ref`, `for-each-ref`, `update-ref`, `show`, `ls-files`, `write-tree`, `reset`, `clean`, `worktree add|list|remove|prune`. A `git_stub = True` macro option gives a crate's tests the stub as a runfile and `TDDY_GIT_BIN` pointing at it. The three tests that need only these come back. Every test, cargo and Bazel, runs the stub from here on: `./test` builds and exports it, CI ships and exports it, the Bazel macro gives it to every test target. A test needing a later capability is marked `host_git_until(<node>)` and stays on real git until that node.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` put 55 crates on Bazel; this streak takes the crates behind `tddy-service` and the
tests streak 1 left out, one cause per PR.

## Proposed changes

**Changing:** `tddy-git-stub`, `tddy-git`, `tddy-agent-backend` — their excluded tests run under Bazel.

**Staying the same:** production behaviour (`git` when `TDDY_GIT_BIN` is unset), `flake.nix`, `./dev`.

## Impact analysis

- **Technical:** Bazel files (and the named Rust changes); a Bazel-only diff runs the full cargo CI
  (`ci-web-only.ts` fails closed), which is the proof nothing in cargo broke.
- **Users / developers:** none unless they run Bazel.

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-22-bazel-rust-2-git-stub-local.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-local.txt` exits 0 on this host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0
- [ ] Every test left out is recorded in a `docs/dev/todo/` file with the cause it failed for
- [ ] The PR's CI run is green with every cargo test on the stub or marked for a later node
