# Initial discovery — stacked web-only CI classification (#snapshot-only 2/3)

## Combined conclusions

- The rolling `snapshot` pre-release (docs/dev/guides/ci.md § Snapshot release) publishes
  `tddy-snapshot-x86_64-unknown-linux-gnu.tar.gz`, `tddy-snapshot-aarch64-unknown-linux-gnu.tar.gz`,
  `tddy-web-snapshot.tar.gz` and `SHA256SUMS` from the newest green master. Linux only; macOS is not built.
- PR #1228 (merged) makes web-only CI PRs skip Rust and stage `tddy-coder` and `examples/echo_server`
  from that tarball into `TDDY_WORKSPACE_BIN_DIR`, verified against `SHA256SUMS`, with no cargo fallback.
  Local snapshot mode reuses exactly that staging contract.
- Tests resolve workspace binaries through `packages/tddy-workspace-bins` (`TDDY_WORKSPACE_BIN_DIR`
  env, else the test executable's profile dir). The daemon resolves runtime binaries as siblings of
  `current_exe()` then bare `PATH` names with no existence check (`scripts/dev-runtime-binaries.sh`).
- Build entry points that can compile Rust: `./dev` (nix shell passthrough), `./test`, `./release`,
  `./web-dev`/`./desktop-dev` (`cargo build` of `BUILD_TARGETS`/`DEV_RUNTIME_PACKAGES`), direct `cargo`.
- `.cargo/config.toml` is committed and project-wide, so it cannot carry per-worktree state. Per-worktree
  state belongs in the gitignored `.tddy/` directory (session state already lives there).
- Step 2b: no `docs/dev/todo/` entry and no `packages/*/docs/code-issues/` entry blocks this work. The
  relevant packages (scripts, tddy-web) carry no claimed issue in the files this streak touches.

## Exploration 1 — CI snapshot and web-only staging

- Read `docs/dev/guides/ci.md` § Snapshot release and § Web-only and docs-only PRs.
- Read `scripts/ci-web-only.ts`: fail-closed classifier; web-only means every changed path is a JS
  workspace package or a recognised web CI input. This is the allowlist Q7 reuses to mark nodes.
- Read `.github/workflows/web.yml` "Stage the snapshot binaries": downloads the tarball, verifies
  `SHA256SUMS`, unpacks `tddy-coder` and `examples/echo_server` into `TDDY_WORKSPACE_BIN_DIR`.
- Confirmed `gh pr view 1228`: MERGED, `feat(ci): web-only PRs skip Rust CI and use snapshot binaries`.

## Exploration 3 — the stacked-PR hole in web-only CI

- `build-gate.yml` runs `scripts/ci-web-only.ts --base <PR base sha> --head <PR head sha>`; the script diffs `base...head`.
- For a PR stacked on an unmerged Rust-changing PR, that diff is only the top PR's own files, so a frontend-only top PR classifies `web-only` and its web shards stage the master `snapshot` binaries — which do not contain the parent PR's Rust changes. The frontend is then tested against the wrong backend.
- Fix direction (operator Q11=A): classify on the cumulative diff from the merge-base with `master` to head. A Rust path anywhere in the stack then forces `full`, fail-closed, exactly as an unknown path already does.

## Exploration 2 — local binary resolution and build entry points

- Read `scripts/dev-runtime-binaries.sh`: `DEV_RUNTIME_PACKAGES` is the runtime-invocable set shared by
  `./web-dev` and `./desktop-dev`; a missing sibling is not a build error.
- Read `./dev` (nix passthrough), `./test` (builds coder/tools then `cargo test`), `./web-dev` header
  (`BUILD_TARGETS`, `--build`), `flake.nix` (rust toolchain in dev shell), `.cargo/config.toml`
  (committed, macOS rustflags only).
- Snapshot asset set covers every binary `./install` ships plus `examples/echo_server`, so a snapshot
  cache dir can serve as `TDDY_WORKSPACE_BIN_DIR` and as the daemon's sibling dir without copying
  into `target/`.
