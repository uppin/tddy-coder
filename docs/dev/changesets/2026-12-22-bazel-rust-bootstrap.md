# 2026-12-22 — Bazel beside cargo, starting with tddy-fs

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust` 1/11 (`bootstrap`, #1292, base `master`)

Bazel builds part of the Rust workspace beside nix + cargo, on developer hosts only — no CI job, and
nothing in `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev` or `.cargo/config.toml` changes.

- **Bootstrap:** `.bazelversion` (9.3.3), `MODULE.bazel` (rules_rust 0.75.0, rustc 1.94.1,
  `crate.from_cargo` over `//:Cargo.toml` + `//:Cargo.lock`, four host triples), `REPO.bazel`
  (`target`, `node_modules`, `.worktrees`, nix profiles, `tmp` ignored), root and `bazel/` BUILD files.
- **`.bazelrc`:** strict action env; `~/.cache/bazel-repository-cache` and `~/.cache/bazel-disk-cache`
  (10 GB / 30 days) shared by every worktree; no convenience symlinks; `try-import user.bazelrc`.
- **`tddy_rust_crate`** (`bazel/rust.bzl`): library, binaries, `<name>-unit` and one `test-<stem>` per
  `tests/*.rs`, third-party deps via `all_crate_deps`, package files as test data, `CARGO_MANIFEST_DIR`
  resolvable at test run time.
- **`tddy-fs`** on Bazel: `bazel/acceptance/bootstrap.txt` passes — 6 labels built, 5/5 test targets
  (11 + 1 + 8 + 26 + 5 tests). The guard walk follows symlinked files, since runfiles are symlinks
  ([tddy-fs entry](../../../packages/tddy-fs/docs/changesets/2026-12-22-guard-follows-symlinked-files.md)).
- **`scripts/bazel-acceptance.sh`** checks `build` / `test` / `excluded` lists under `env -i` with a
  nix-free `PATH`, passing `USE_BAZEL_VERSION` from `.bazelversion` and `--nohome_rc`.
- **Decisions, against the plan:** only the root manifest in `manifests` (rules_rust watches the
  members); `MODULE.bazel.lock` git-ignored (~5 MB of generated crate_universe output that every
  `Cargo.lock` change would leave stale). Crate **downloads** go through the host's `:3080` proxy with
  a downloader rewrite in the uncommitted `user.bazelrc` — proven by a forced fetch of all 32 tddy-fs
  crate repos into an empty repository cache, with `static.crates.io` blocked; **resolution** reads
  crates.io directly (crate_universe isolates `CARGO_HOME`; `CARGO_BAZEL_ISOLATED=false` fails).
- **Left out:** 78 crates, one cause TODO each in `docs/dev/todo/2026-12-22-bazel-*.md`. No tddy-fs
  test is excluded.
- **Docs:** [guides/bazel.md](../guides/bazel.md), [ft/build/bazel.md](../../ft/build/bazel.md), an
  `AGENTS.md` Toolchain paragraph, and the
  [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md) skill with the 11
  lessons this PR hit.

Scoped: `./test -p tddy-fs` green; clippy and fmt clean for `tddy-fs`; `scripts/bazel-acceptance.sh
--all` ✓.
