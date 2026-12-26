# 2026-12-25 — Bazel for the Rust crates, streak 3 (11/12): a Bazel PR check over the affected targets and their dependents

**Type:** Feature (CI / build infrastructure)

`#bazel-rust-3` 11/12 (PR #1362). Operator request, 2026-12-25: build and run PR checks on Bazel for Rust — the targets a
change touches and the targets that depend on them. This reverses "Bazel runs on developer hosts only, no CI job"; cargo
stays the build of record.

- **`.github/workflows/bazel.yml`** (`Bazel`): the build gate first (a draft builds only with `#forcebuild`), then one job
  on `ubuntu-24.04` when `build == 'true' && mode == 'full'`. Not a required check; `snapshot.yml` does not wait on it.
  `#forcebuild` dispatches it beside `ci.yml` and `vm-tests.yml`.
- **`scripts/bazel-affected.ts`**: one `bazel query //... --output=streamed_jsonproto` is read into rules with their
  `ruleInput`s; the PR's cumulative diff (merge-base with `origin/master`, so a stacked PR builds the stack below)
  seeds the changed input files, every target of a package whose `BUILD.bazel` changed or that lost a file, and the
  reverse closure picks every dependent. `MODULE.bazel`, `.bazelversion`, `.bazelrc`, `.bazelignore`, `REPO.bazel`, the
  root `BUILD.bazel`, `bazel/` (not `bazel/acceptance/`), any `*.bzl`, `Cargo.lock`, any `Cargo.toml` and the check's own
  files force a full build, as does a dispatch. The selection is written as an acceptance list and run by
  `scripts/bazel-acceptance.sh`, so CI runs Bazel exactly as a developer does; non-hermetic tests are built, not run;
  `manual` targets are left out.
- **`.bazelrc`**: a `ci` config (download retries, plain progress, `CARGO_BAZEL_TIMEOUT=1800`), turned on by the job
  through the untracked `user.bazelrc`.
- **Docs**: `AGENTS.md` (Toolchain), `docs/dev/guides/bazel.md` § CI, `docs/dev/guides/ci.md` § Bazel check and the
  required-checks note, the `migration-to-bazel` skill's rules and lesson 82.

Evidence: `bun test ./scripts/bazel-affected.test.ts ./scripts/bazel-ci.test.ts` — 79 pass. On this host the selection read
the real query (1,551 rules, 120 packages, ~0.3 s): a `tddy-git-exec` source selects 77 builds and 1,059 tests (it sits
under every test through the stub git), a `docs/` change selects nothing, a full run is 266 builds, 1,249 tests and 18
non-hermetic tests. Every run is cold until the cache of 12/12 (#1363).

Decisions: the Ubuntu 24.04 x86_64 runner (operator decision 2026-12-25, over the macOS host the layer was proven on),
with no C toolchain or media `-dev` packages installed by the job — clang, `libclang` and the media sysroot come from
Bazel's hermetic toolchain (#1369), which this check depends on; only `pkg-config` and `zsh` come from apt —
no WebKitGTK/GTK stack, since under Bazel `tddy-desktop` is macOS-only (#1348) and `--config=ci` sets
`--skip_incompatible_explicit_targets` for the explicit labels the query-based selection names; the graph from one query with the closure in TypeScript rather than `rdeps(//..., set(files))`, which fails on
any file no target declares; a separate workflow so a red `Bazel` run never holds the snapshot release.

At wrap time the stack below (#1340–#1348) was still at its contract stage, so this PR's own full `Bazel` run reports their
red until they are green.
