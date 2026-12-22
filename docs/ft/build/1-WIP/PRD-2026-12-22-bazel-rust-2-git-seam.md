# PRD: Bazel for the Rust crates, streak 2 — resolve the git executable at one point, overridable by TDDY_GIT_BIN

**Date**: 2026-12-22
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-2 3/19`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

Today 176 `Command::new("git")` sites in 61 source files across 25 crates spawn git, and nothing names the executable once. This node adds the leaf crate `tddy-git-exec`: `git_program()` reads `TDDY_GIT_BIN` — unset, it is `git` on `PATH` and production behaves as today; set, it must be an executable file or the call fails naming it, never falling back to `PATH`. `git_command()` (std) and `tokio_git_command()` (feature `tokio`) build on it, and every source spawn site goes through them. A guard test fails on any `Command::new("git")` outside the crate. This is the operator's decision of 2026-12-22: tests run against a stub git (n8, n11, n13), reached through this one switch.

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` put 55 crates on Bazel; this streak takes the crates behind `tddy-service` and the
tests streak 1 left out, one cause per PR.

## Proposed changes

**Changing:** `tddy-git-exec`, `tddy-git`, `tddy-worktree-service`, `tddy-work-queue`, `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-worktree`, `tddy-workflow-recipes`, `tddy-tool-engine`, `tddy-session-sync`, `tddy-session-agents`, `tddy-zed-extensions`, `tddy-testing-commons`, `tddy-subagent-worktree`, `tddy-spawn`, `tddy-session-split`, `tddy-session-files`, `tddy-session-activity`, `tddy-sandbox`, `tddy-projects`, `tddy-presenter`, `tddy-e2e`, `tddy-daemon-sandbox`, `tddy-code-restructuring`, `tddy-agent-backend` — their excluded tests run under Bazel.

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, CI workflows, and the crates'
Rust sources except where the changeset's Responsibility names a Bazel-required change (each kept cargo-green).

## Impact analysis

- **Technical:** Bazel files (and the named Rust changes); a Bazel-only diff runs the full cargo CI
  (`ci-web-only.ts` fails closed), which is the proof nothing in cargo broke.
- **Users / developers:** none unless they run Bazel.

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-22-bazel-rust-2-git-seam.md` (§ Green steps).

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/git-seam.txt` exits 0 on this host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0
- [ ] Every test left out is recorded in a `docs/dev/todo/` file with the cause it failed for
- [ ] The PR's cargo CI is green
