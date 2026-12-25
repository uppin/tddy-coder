# PRD: Bazel PR check — build and test the affected targets and their dependents

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Stack**: `#bazel-rust-3` 11/12 · **Branch**: `feature/bazel-rust-3/bazel-pr-checks`
**Changeset**: [2026-12-25-bazel-rust-3-bazel-pr-checks.md](./2026-12-25-bazel-rust-3-bazel-pr-checks.md)

## Operator request (verbatim, 2026-12-25)

> as the tip of bazel 3rd wave, we should start building and running PR checks on bazel-only paths for
> rust. The build should be 1) build targets that are touched; 2) build dependent targets; 3) ideally, we
> should use github facilities to publish build cache and re-use it in PRS. 4) github-based cache should
> have some retention policy not to run out of it

This PR delivers **1)** and **2)**. Items **3)** and **4)** are the next node,
`feature/bazel-rust-3/bazel-ci-cache` (`#bazel-rust-3` 12/12), which builds on this one's workflow.

## Problem

After `#bazel-rust-3` 10/10 the whole Rust workspace builds on Bazel (`_OFF_BAZEL` is empty), but only on
developer hosts: CI runs no Bazel job, so a PR can break the Bazel build — a `BUILD.bazel` that misses a
new dependency, a test that only passes under cargo's environment, a macro change — and nothing notices
until the next person runs `scripts/bazel-acceptance.sh --all` by hand. Lesson 64(h) in the
`migration-to-bazel` skill is exactly that failure.

## What changes for whom

| Who | Before | After |
|---|---|---|
| A PR author touching Rust or Bazel files | no Bazel signal on the PR | a **`Bazel`** check builds every Bazel target the PR's changes reach, plus everything that depends on them, and runs the hermetic tests among them |
| A PR author touching only web or docs | — | the `Bazel` check is skipped (the build gate's `mode` is not `full`) |
| A reviewer | must run the acceptance runner locally to know | reads the check; its log lists the selected targets and why |
| cargo | build of record | **still the build of record.** `Bazel` is not a required check and does not feed the snapshot release |

## Behaviour

1. **Trigger.** A new workflow, `.github/workflows/bazel.yml` (name `Bazel`), runs on `pull_request`
   (the same event types as `ci.yml`) and on `workflow_dispatch`. Its first job is the existing build
   gate (`build-gate.yml`): a draft builds only with a `#forcebuild` comment, and the job runs only when
   `build == 'true'` and `mode == 'full'`.
2. **Which changes count.** The PR's **cumulative** diff, from the merge-base with `origin/master` to the
   head — the same rule as the gate's mode classifier, so a node stacked on unmerged Bazel changes builds
   those too.
3. **Selection** (`scripts/bazel-affected.ts`, a pure function over the change list and the Bazel graph):
   - **Full rebuild** (fail-closed) when any changed path can change how *every* target builds:
     `MODULE.bazel`, `.bazelversion`, `.bazelrc`, `.bazelignore`, `REPO.bazel`, the root `BUILD.bazel`,
     anything under `bazel/` except the acceptance lists in `bazel/acceptance/`, any `*.bzl`, `Cargo.lock`, any `Cargo.toml`, and the selection machinery
     itself (`scripts/bazel-affected.ts`, `scripts/bazel-acceptance.sh`, `scripts/real-git.ts`,
     `.github/workflows/bazel.yml`, `.github/workflows/build-gate.yml`). A `workflow_dispatch` is always
     full.
   - **Touched targets** otherwise: a changed file that is an input of a Bazel target seeds that file; a
     changed or deleted `BUILD.bazel`, or a deleted file, seeds every target of its package (something
     there may have globbed it). A file that no target reads seeds nothing.
   - **Dependents**: every target that reaches a seed through its inputs, transitively.
   - **None**: when nothing is seeded, the job reports `no Bazel target affected` and passes.
4. **What runs.** The selection is written as an acceptance list and handed to
   `scripts/bazel-acceptance.sh`, so CI runs Bazel exactly the way a developer's acceptance check does
   (`env -i`, the committed `.bazelversion`, `--nohome_rc`, `--keep_going`):
   - `build` for every selected non-test target,
   - `test` for every selected hermetic test target,
   - `qemu-test` / `nonhermetic-test <tag>` for a selected test tagged `nonhermetic` — **built, not run**,
     as the runner already does for them,
   - targets tagged `manual` are left out.
5. **Runner.** GitHub-hosted **macOS arm64** (`macos-15`): the host the Bazel layer is proven on (Xcode
   clang; Linux needs clang++ ≥ 21 and system headers no Ubuntu image ships). Bazel comes from the
   image's preinstalled bazelisk, pinned to `.bazelversion` by the runner.
6. **CI flags** live in a `ci` config in `.bazelrc` (`common:ci …`: download retries, no curses, a longer
   crate_universe splice timeout); the job turns it on through the untracked `user.bazelrc` the
   workspace already `try-import`s.
7. **No cache yet.** This node keeps no Bazel cache between runs: every run starts cold. The cache, its key
   scheme and its retention are 12/12.
8. **`#forcebuild` dispatches it too**: `forcebuild.yml` adds `gh workflow run bazel.yml` beside `ci.yml`
   and `vm-tests.yml` (effective once merged — `issue_comment` workflows run from `master`).

## Acceptance criteria

- **AC1** — the selection is a pure, unit-tested function: given a change list and a Bazel graph it returns
  `full`, `affected` (seeds, build, test, non-hermetic lists) or `none`, with no git, GitHub or Bazel call.
- **AC2** — every full-rebuild trigger above forces `full`; an unknown path outside every target's inputs
  forces nothing.
- **AC3** — a modified source file selects the targets that read it and all their transitive dependents,
  and nothing else; a deleted file or changed `BUILD.bazel` selects its whole package plus dependents.
- **AC4** — non-hermetic tests are emitted as build-only lines with their tag; `manual` targets never appear.
- **AC5** — the emitted list is accepted by `scripts/bazel-acceptance.sh` unchanged (directive grammar).
- **AC6** — the parser reads `bazel query //... --output=streamed_jsonproto` (rules, their `ruleInput`
  and `tags`) into the graph; proven against a captured sample of the real query.
- **AC7** — `bazel.yml` is pinned as data: gate first; job gated on `build == 'true' && mode == 'full'`;
  `macos-15`; full-history checkout; selection then acceptance runner; no cache save or restore; not
  referenced by `snapshot.yml`; `forcebuild.yml` dispatches it.
- **AC8** — the new script tests run in `ci.yml`'s *CI script tests* step.
- **AC9** — `AGENTS.md`, `docs/dev/guides/bazel.md`, `docs/dev/guides/ci.md` and the `migration-to-bazel`
  skill no longer say CI runs no Bazel job; they describe the `Bazel` check and keep cargo as the build of
  record. The skill records the lesson this node hit.
- **AC10** — the check runs green on this PR's own CI (a full run, since the stack below changes `MODULE.bazel`).

## Out of scope

- The build cache, its publication from `master`, PR reuse and retention (12/12).
- Making `Bazel` a required check, or Bazel replacing any cargo job.
- Linux (or arm64 Linux) Bazel runners — needs a hermetic clang ≥ 21 toolchain decision.
- Running non-hermetic tests (`qemu`, `host-root`, `cgroups`) in CI.
