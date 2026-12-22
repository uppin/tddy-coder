# 2026-12-22 — Bazel: sibling-sources

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 1/19 (`sibling-sources`, #1306, base `master`)

- **Macro (own commit):** `tddy_rust_crate` declares `<name>-cargo-files`: `Cargo.toml`, `build.rs`, `src/**`, `tests/**`,
  `benches/**`, `examples/**`, each glob `allow_empty`. No new argument; existing callers unchanged.
- **Root `BUILD.bazel`:** `_ON_BAZEL` and `_OFF_BAZEL` together are the workspace `members` (55 + 79, including
  `tddy-desktop/src-tauri`); `cargo-files-off-bazel` globs the off-Bazel crates, `workspace-cargo-files` is everything plus the
  root manifest and lock. A crate that gains a `BUILD.bazel` moves between the lists in its own PR.
- **Tests re-enabled (6):** `tddy-core` `core_facade_shape`, `core_foundations_shape`, `session_store_shape` (their 15 siblings'
  `-cargo-files`); `tddy-daemon-extensions` `livekit_is_a_satellite`, `telegram_is_a_satellite` (`//:workspace-cargo-files` and the
  toolchain cargo through `test_run_env`); `tddy-remote-shell` `one_ssh_spawn_site` (`//:workspace-cargo-files`).
- **`tddy-testing-commons`:** `rustc_env = {"CARGO_MANIFEST_DIR": "packages/tddy-testing-commons"}` — `WorkspaceGraph::load()` runs cargo
  there on behalf of its dependents' tests, and the sandbox path rustc would bake in is gone at run time.
- **No Rust changed.** The tests assert what they did.
- **List:** `bazel/acceptance/sibling-sources.txt` (6 targets); `--all` passes (13 lists). The six `excluded` lines left
  `core-crates.txt`, `rpc-transports.txt` and `runtime-libs.txt`; the `tddy-core` and `tddy-daemon-extensions` TODOs are deleted and the
  `tddy-remote-shell` one lost its row.
- **Checked:** dropping `tddy-session-store`'s filegroup from `tddy-core`'s `test_data` fails `session_store_shape`, naming that crate.
- **Skill:** [`migration-to-bazel`](../../.agents/skills/migration-to-bazel/SKILL.md) lessons 39 (cargo files, the two lists, nested members)
  and 40 (a `NotFound` from a missing working directory; a dependency's compile-time manifest dir).
