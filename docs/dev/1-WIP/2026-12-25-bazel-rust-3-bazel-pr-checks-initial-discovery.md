# Initial discovery: Bazel PR checks (`#bazel-rust-3` 11/12 and 12/12)

**Date**: 2026-12-25 · read on `feature/bazel-rust-3/bazel-pr-checks` at `978dbf8133` (the tip of #1348).
Shared by both nodes; 12/12's changeset links here.

## CI today

- `ci.yml`, `web.yml`, `vm-tests.yml`, `storybook.yml` on `ubuntu-latest` / `ubuntu-24.04-arm`; every
  Rust job runs in the nix shell through `./dev`. No workflow names Bazel.
- `build-gate.yml` (reusable) outputs `build` (draft gate, sticky `#forcebuild`), `profile`
  (`release` on master) and `mode` (`full` | `web-only` | `docs-only`, from the **cumulative** diff since
  the merge-base with `origin/master`, `scripts/ci-web-only.ts`; unknown paths are `full`).
- `forcebuild.yml` (runs from `master`, `issue_comment`) dispatches `ci.yml` and `vm-tests.yml` on the
  PR head.
- `snapshot.yml` runs on `workflow_run` of `CI` and `Web` only. A new workflow named `Bazel` cannot hold it.
- CI script tests: `ci.yml` › `generated-code` › *CI script tests* lists every `scripts/*.test.ts` by
  name; workflow properties are pinned by reading YAML as data (`scripts/master-release-ci.test.ts`).
- Required checks (`master` ruleset): `Rust lint`, `Rust build`, `Rust tests`, `Web build`, `Web lint`,
  `Web tests shard 1–3/3`.

## The Actions cache today (ci.md § Caching and the 10 GB budget)

- Writers: nix store (`Rust build` only, capped 5 GB), `Swatinem/rust-cache` keys `lint` (registry only),
  `test-shard-1..3`, `build`, `build-arm64` — written **only on master** (through the `Cache feed` jobs);
  PRs restore. Plus `webrtc-<tag>-<triple>` (Linux libwebrtc, ~150 MB each).
- On 2026-12-06 the budget was over by a few GB and an evicted `test-shard-2` key cost 41 minutes.
  **Any Bazel cache competes with these for the same 10 GB.**

## GitHub cache facts relied on

Source: <https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching>, read
2026-12-25.

- **Default limits**: 10 GB per repository; admins can raise it, and usage beyond 10 GB is billed.
  Entries not accessed in over 7 days are removed. Past the limit, GitHub saves the new entry and evicts in
  order of last access (LRU) until under the limit.
- **Restrictions for accessing a cache**: a run restores caches from its own branch or the default branch;
  a `pull_request` run also from its base branch. A `pull_request` run's own save is scoped to
  `refs/pull/<n>/merge`. A stacked PR's base branch has no push-event runs, so in practice it restores
  `master`'s.
- 200 uploads/min and 1500 downloads/min per repository.
- An existing key cannot be overwritten; a new save needs a new key.
- Deletion (12/12): `gh cache delete <key|id>` / `DELETE /repos/{owner}/{repo}/actions/caches/{id}`,
  `actions: write` (Managing caches page; to confirm when 12/12 goes green).

## The Bazel layer

- Bazel 9.3.3 via bazelisk; `.bazelrc` sets strict action env, a shared `--disk_cache`
  (`~/.cache/bazel-disk-cache`, GC 10 GB / 30 d) and `--repository_cache`, and `try-import`s an untracked
  `user.bazelrc`.
- C toolchain: the host's Xcode/CLT clang. Linux needs clang++ ≥ 21 plus glib/pipewire/webkit2gtk
  headers (tauri-desktop changeset, `bazel.md`).
- `scripts/bazel-acceptance.sh`: list grammar `build` / `test` / `qemu-test` / `nonhermetic-test <tag>` /
  `excluded`; runs `env -i` with a nix-free `PATH`, `USE_BAZEL_VERSION`, `--nohome_rc`, `--keep_going`;
  dies on an empty list.
- `tddy_rust_crate` tags non-hermetic tests `external`, `no-sandbox`, `nonhermetic` and the capability tag
  (`qemu`, `host-root`, `cgroups`; #1355 adds one).
- No `target_compatible_with` anywhere in the repo, so explicitly named targets never hit the
  "incompatible" error.
- Measured on this host: the shared disk cache sits at its 10 GB cap; the repository cache is 8.8 GB (it
  holds the repo contents cache of every worktree's extracted crates, ~2 GB of it per the guide).
- On this low-bandwidth host a cold worktree's first `bazel query` failed: crate_universe's splice reads
  the crates.io index and hit rules_rust's 600 s default (`CARGO_BAZEL_TIMEOUT` raises it).
