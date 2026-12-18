# Changeset: Move Session Pointers to tddy Home and Remove Repo .tddy/session.json

**Date**: 2026-12-15
**PR**: #1246
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 5 — cross-crate migration across 6 packages (`tddy-agent-backend`, `tddy-agent-launch`, `tddy-session-split`, `tddy-session-lifecycle`, `tddy-tools`, `tddy-tools-cli`), removes upward pointer walk and repo `.tddy/session.json` across all 4 writers (operator confirmed keeping as one atomic node matching queue `n108`)
**Snapshot mode:** full

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-15-home-session-pointer-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Own the complete migration of session pointers out of repositories into `<tddy_home>` and the deletion of `<repo>/.tddy/session.json` + upward directory walking:
- `tddy_agent_backend::session_pointer::{write_session_tools_wrapper, write_session_tools_wrapper_on, prepend_path_entry, SESSION_TOOLS_BIN_SUBDIR}` — create `<dir>/bin/tddy-tools` (`0755`, `exec '<real_tddy_tools>' --session-file '<pointer>' "$@"`) and prepend `<dir>/bin` to `PATH`.
- Migrate all 4 writers (`tddy-agent-backend` headless turns, `tddy-agent-launch` CLI local + remote/SSH, `tddy-session-split` split sessions, `tddy-session-lifecycle` headless Codex conversations) to write `session.json` inside `<tddy_home>` and expose it via `<session_dir>/bin/tddy-tools` on `PATH` (or `--session-file` on MCP args).
- Delete `SESSION_POINTER_FILE` (`".tddy/session.json"`), `find_session_pointer`, and `find_session_pointer_on` from `tddy-agent-backend`, and delete the legacy upward-walk fallback from `tddy-tools::session_source`.

## Boundaries

- Does **not** implement `--session-file` parsing or env-first precedence in `tddy-tools` — consumes those from `n1` (`feature/session-isolation/env-session-source`, queue `n107`).
- Does **not** implement the daemon startup sweep of dead-owner `session.json` files — that lives in `n2` (`feature/session-isolation/sweep-dead-pointers`, queue `n109`).
- Does **not** change startup refusal logging (`n3`, `feature/session-isolation/log-startup-refusal`, queue `n110`).
- Does **not** touch non-pointer files under `.tddy/` (such as hooks, target `tddy-tools` send/monitor shim in `tddy-host-roster`, or `.tddy/attachments`).
- Does **not** modify `sweep_headless_dirs_on` or `drop_old_project_stack_records_on` (`n5`, `feature/session-isolation/cross-session-isolation`, queue `n111`).

## Placement

**Streak:** `#session-isolation` — n4 of 5 (queue item `n108`)
**Unit:** stack `env-session-source` — position 3 of 4 (n1 · n2 · **n4** · n5)
**Base:** `feature/session-isolation/sweep-dead-pointers` (n2, #1244)
**Snapshot mode:** full — modifies Rust crates across the workspace
**Why stacked:** Consumes `n1` (#1242)'s `--session-file` flag and `read_session_pointer{,_on}` (behaviour need) and sits above `n2` (#1244) in the linear stack so `n5` inherits `n1`, `n2`, and `n4` together.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` `env-session-source` (#1242) | `tddy_agent_backend::session_pointer::{SESSION_POINTER_FILENAME, read_session_pointer, read_session_pointer_on}`, `tddy_tools::session_source::resolve_session_with_file`, and `tddy-tools --session-file <path>` | Every per-session `bin/tddy-tools` wrapper and inline-MCP Codex registration invokes `tddy-tools --session-file <pointer>` | Re-implement `--session-file`, env-first precedence, or `read_session_pointer{,_on}` |
| `n2` `sweep-dead-pointers` (#1244) | `tddy_agent_launch::session_pointer_sweep` wired in `tddy-daemon/src/runtime/last_run_sweep.rs` | Sweeps the exact `<tddy_data_dir>/sessions/*/session.json`, `sessions/*/context/session.json`, and `headless/*/session.json` paths this PR writes | Touch `session_pointer_sweep.rs` or `last_run_sweep.rs` |

## Draft PR contract

First push (commit 2 of this PR, before `/green` implements the bodies):
- Published surface in `tddy-agent-backend::session_pointer`:
  - `pub const SESSION_TOOLS_BIN_SUBDIR: &str = "bin";`
  - `pub fn write_session_tools_wrapper(bin_dir: &Path, real_tddy_tools: &Path, pointer_path: &Path) -> Result<PathBuf, SessionPointerError>`
  - `pub fn write_session_tools_wrapper_on(fs: &dyn tddy_fs::Fs, bin_dir: &Path, real_tddy_tools: &Path, pointer_path: &Path) -> Result<PathBuf, SessionPointerError>`
  - `pub fn prepend_path_entry(env: &mut Vec<(String, String)>, bin_dir: &Path)`
  (Bodies stubbed `// TODO(n4): implement`; legacy `find_session_pointer` stays compilable until `/green` migrates all callers and deletes it in this same PR.)
- Failing acceptance tests specifying:
  - per-session `bin/tddy-tools` wrapper writes executable script, prepends `PATH`, reaches session from an unrelated `cwd` via `--session-file`, and leaves zero `.tddy/session.json` in the repo;
  - `TurnFiles::write_session_pointer` writes into `session_dir` (never `workdir/.tddy/session.json`);
  - `tddy-tools::session_source` ignores a `.tddy/session.json` planted in `cwd` or an ancestor once the upward walk is removed.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** no — acceptance tests run the per-session `bin/tddy-tools` wrapper which invokes `tddy-tools --session-file <path>`, requiring `n1` (`feature/session-isolation/env-session-source`) to be green first
**Concurrent with:** none (sole Wave 2 node)
**Blocks:** n5 (`feature/session-isolation/cross-session-isolation`)

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5      n1 → n2      n2 ⇒ n5      n4 ⇒ n5      (n3: standalone)

## Affected Packages

- **tddy-agent-backend**: [README.md](../../../packages/tddy-agent-backend/README.md), [architecture.md](../../../packages/tddy-agent-backend/docs/architecture.md) — add wrapper/PATH helpers, move `TurnFiles` / `SpecHeadlessBackend` pointer out of `workdir`, delete `SESSION_POINTER_FILE` and `find_session_pointer{,_on}`
- **tddy-agent-launch**: [module-layout.md](../../../packages/tddy-agent-launch/docs/module-layout.md) — move CLI (local + remote) and split pointers to `<tddy_home>` + per-session `bin/tddy-tools` wrapper
- **tddy-session-split**: [module-layout.md](../../../packages/tddy-session-split/docs/module-layout.md) — write split session pointer as `session.json` in context dir + wrapper on `PATH`
- **tddy-session-lifecycle**: [coding-agent-launcher.md](../../../packages/tddy-session-lifecycle/docs/coding-agent-launcher.md) — write Codex conversation pointer as `<scratch_dir>/session.json` + pass `--session-file`
- **tddy-tools**: [session-resolution.md](../../../packages/tddy-tools/docs/session-resolution.md) — remove upward `.tddy/session.json` directory walk from `session_source.rs`
- **tddy-tools-cli**: [README.md](../../../packages/tddy-tools-cli/README.md) — update CLI tests (`session_pointer_submit`, `notify_cli_acceptance`, `cli_integration`) to use `--session-file` / wrapper

## Related Feature Documentation

- [PRD-2026-12-15-home-session-pointer.md](../../ft/daemon/1-WIP/PRD-2026-12-15-home-session-pointer.md)

## Summary

Move all four session-pointer writers out of repositories into `<tddy_home>` (`session.json`), give agent shells a per-session `<session_dir>/bin/tddy-tools` `PATH` wrapper passing `--session-file`, and delete `<repo>/.tddy/session.json` creation and the upward directory walk completely.

## Background

Per operator decision (2026-12-15), `.tddy/session.json` must not be created inside git repositories at all — per-session state belongs under `<tddy_home>`, and agents discover their session via a per-session `bin/tddy-tools` wrapper on `PATH` passing `--session-file` (preserving zero `TDDY_*` env vars on agent processes and eliminating every cross-worktree/ancestor-repo pointer collision).

## Scope

- [ ] **Package Documentation**: Update docs across all 6 affected crates on wrap
- [ ] **Implementation**: Implement wrapper/PATH helpers, migrate all 4 writers to `<tddy_home>`, delete `SESSION_POINTER_FILE` and `find_session_pointer{,_on}`, remove upward walk from `tddy-tools::session_source`
- [ ] **Testing**: All new and updated unit/integration/acceptance tests passing across touched crates
- [ ] **Integration**: Verify zero `.tddy/session.json` created in any repo during headless turns, CLI starts/resumes, split launches, and Codex headless launches
- [ ] **Technical Debt**: Production readiness gaps addressed
- [ ] **Code Quality**: Scoped clippy and rustfmt clean

## Technical Changes

### State A (Current)

- `tddy-agent-backend::session_pointer` defines `SESSION_POINTER_FILE = ".tddy/session.json"` and `find_session_pointer{,_on}` walking upward to `/`.
- `TurnFiles::write_session_pointer(&workdir, &pointer)` writes `<workdir>/.tddy/session.json` and mutates `info/exclude`.
- `tddy-agent-launch::cli_session_pointer` writes `<worktree>/.tddy/session.json` locally and over SSH/manifest, mutating `info/exclude`.
- `tddy-session-split` writes `<session_dir>/context/.tddy/session.json` and `tddy-session-lifecycle` writes `<scratch_dir>/.tddy/session.json` (relying on `cwd` + upward walk).
- `tddy-tools::session_source` still has fallback #4 calling `find_session_pointer(cwd)`.

### State B (Target)

- `tddy-agent-backend::session_pointer`:
  - `SESSION_POINTER_FILENAME = "session.json"`, `SESSION_TOOLS_BIN_SUBDIR = "bin"`.
  - `write_session_tools_wrapper_on(fs, bin_dir, real_tddy_tools, pointer_path)` creates `<bin_dir>/tddy-tools` (`0755`, POSIX sh script single-quoting both paths via `shell_single_quote` — `#!/bin/sh\nexec '<real_tddy_tools>' --session-file '<pointer_path>' "$@"\n`).
  - `prepend_path_entry(env, bin_dir)` prepends `<bin_dir>` ahead of any existing `PATH` entry in `env` (or inserts `PATH`).
  - `SESSION_POINTER_FILE`, `find_session_pointer`, and `find_session_pointer_on` are **deleted**.
- `TurnFiles` / `SpecHeadlessBackend`:
  - Writes `session.json` (`0600`) into `request.session_dir` (or a per-turn scratch dir under `std::env::temp_dir()` when `session_dir` is `None`) and writes `bin/tddy-tools` wrapping the sibling `tddy-tools` binary; prepends `bin/` to `child_env`'s `PATH`; cleans up written files on `TurnFiles::drop`. Never writes `.tddy/session.json` in `workdir` or touches `info/exclude` for the pointer.
- `tddy-agent-launch` (CLI local + remote/SSH):
  - Local CLI start/resume writes `<session_dir>/session.json` (`0600`) and `<session_dir>/bin/tddy-tools` (`0755`), prepends `<session_dir>/bin` to the agent's `PATH`, and removes `<session_dir>/session.json` on exit/delete. Never touches `worktree/.tddy/session.json` or `info/exclude`.
  - Remote/SSH launches write `$HOME/.tddy/sessions/<session_id>/session.json` (`0600`) + `$HOME/.tddy/sessions/<session_id>/bin/tddy-tools` (`0755`) (preserving `#host-launch` 4/5's target `send`/`monitor` shim precedence as appropriate) and never touch `worktree/.tddy/session.json` or `info/exclude`.
- `tddy-session-split`:
  - Writes `<context_dir>/session.json` (inside `<session_dir>/context/`, matching `n2`'s startup sweep) + `<session_dir>/bin/tddy-tools` on `PATH`.
- `tddy-session-lifecycle::coding_agent_launcher::headless`:
  - Writes `<scratch_dir>/session.json` and passes `["--session-file", "<scratch_dir>/session.json", "--mcp"]` on `McpServerSpec` (no `cwd` walk required).
- `tddy-tools::session_source`:
  - Strictly `--socket` → `--session-file` → environment (`TDDY_REMOTE_*`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`) → `SessionNotFound::Nowhere` (message updated to name `--socket`, `--session-file`, and environment variables — no `.tddy/session.json`).

### Delta (What's Changing)

#### tddy-agent-backend
- Add `SESSION_TOOLS_BIN_SUBDIR`, `write_session_tools_wrapper{,_on}`, `prepend_path_entry` in `src/session_pointer.rs`.
- Update `TurnFiles::write_session_pointer` to write `<pointer_dir>/session.json` (no `info/exclude`, never in `workdir`).
- Update `SpecHeadlessBackend::invoke` to place pointer + `bin/tddy-tools` wrapper in `session_dir` (or temp dir) and prepend `bin/` to `PATH`.
- Delete `SESSION_POINTER_FILE`, `find_session_pointer`, `find_session_pointer_on`.

#### tddy-agent-launch
- Update `cli_session_pointer.rs`, `slot_files_over_shell.rs`, `launch_manifest.rs`, `split_session_pointers.rs`, `opencode_cli_spawn/{start_steps,resume,harness_launch}.rs`, and `svc_signal_delete_session.rs` to place/remove `<session_dir>/session.json` + `<session_dir>/bin/tddy-tools` (local & remote `$HOME/.tddy/sessions/<id>/`) with zero repo `.tddy/session.json` writes.

#### tddy-session-split & tddy-session-lifecycle
- Update `split_session.rs` / `svc_spawn_split_agent/launch.rs` to write `<context_dir>/session.json` + `<session_dir>/bin/tddy-tools`.
- Update `coding_agent_launcher/headless.rs` to write `<scratch_dir>/session.json` and pass `--session-file` in `McpServerSpec::args`.

#### tddy-tools & tddy-tools-cli
- Remove the legacy `find_session_pointer` arm from `packages/tddy-tools/src/session_source.rs` and update `SessionNotFound::Nowhere` display text.
- Update existing `.tddy/session.json` test fixtures across `tddy-tools`, `tddy-tools-cli`, `tddy-agent-backend`, `tddy-agent-launch`, `tddy-session-lifecycle`, and `tddy-daemon` to the new `<tddy_home>` + `--session-file` / `bin/tddy-tools` contract.

## Green Steps

1. Rebase onto `n1`/`n2` and confirm `n1` (`--session-file` and `read_session_pointer{,_on}`) is green at `HEAD`.
2. Implement `write_session_tools_wrapper_on`, `write_session_tools_wrapper`, and `prepend_path_entry` in `packages/tddy-agent-backend/src/session_pointer.rs` using `tddy_fs::Fs` (`write_atomic` + `set_mode(0o755)`).
3. Update `TurnFiles::write_session_pointer` and `SpecHeadlessBackend::invoke` (`packages/tddy-agent-backend/src/turn_files.rs`, `src/backend/spec_headless.rs`) to write `session.json` and `bin/tddy-tools` inside `session_dir` (or temp dir when `session_dir` is `None`), prepend `bin/` to child `PATH`, and never write `.tddy/session.json` in `workdir`.
4. Migrate `tddy-agent-launch` (`cli_session_pointer.rs`, `slot_files_over_shell.rs`, `launch_manifest.rs`, `split_session_pointers.rs`, `opencode_cli_spawn/`, `svc_signal_delete_session.rs`) so CLI local launches write `<session_dir>/session.json` + `<session_dir>/bin/tddy-tools` (and remote launches write `$HOME/.tddy/sessions/<id>/session.json` + wrapper) with zero repo `.tddy/session.json` writes or `info/exclude` mutations.
5. Migrate `tddy-session-split` (`split_session.rs`, `svc_spawn_split_agent/launch.rs`) to `<context_dir>/session.json` + `<session_dir>/bin/tddy-tools`, and `tddy-session-lifecycle` (`coding_agent_launcher/headless.rs`) to `<scratch_dir>/session.json` + `--session-file` MCP arg.
6. Remove the legacy `find_session_pointer` fallback from `packages/tddy-tools/src/session_source.rs` and delete `SESSION_POINTER_FILE`, `find_session_pointer`, and `find_session_pointer_on` from `packages/tddy-agent-backend/src/session_pointer.rs`; update `SessionNotFound::Nowhere` text and affected test fixtures.
7. Run `./test -p tddy-agent-backend -p tddy-tools -p tddy-tools-cli -p tddy-agent-launch -p tddy-session-split -p tddy-session-lifecycle` and scoped `cargo clippy ... -- -D warnings` + `cargo fmt --all --check`.

## Implementation Milestones

- [ ] Wrapper & `PATH` helpers implemented and unit tested in `tddy-agent-backend`
- [ ] All 4 session-pointer writers migrated to `<tddy_home>` with zero repo `.tddy/session.json` writes
- [ ] `SESSION_POINTER_FILE` and `find_session_pointer{,_on}` deleted and upward walk removed from `tddy-tools`
- [ ] All scoped crate test suites green

## Testing Plan

### Testing Strategy
- **Primary Test Level**: Integration & binary acceptance tests across `tddy-agent-backend`, `tddy-tools-cli`, `tddy-agent-launch`, `tddy-session-split`, and `tddy-session-lifecycle` proving (a) zero `.tddy/session.json` created inside any git checkout, (b) per-session `bin/tddy-tools` wrapper reaches the session from any `cwd` with zero `TDDY_*` in env, and (c) a planted `.tddy/session.json` in `cwd` or parent directory is completely ignored.

### Coverage Requirements
- [ ] `write_session_tools_wrapper_on` writes `0755` POSIX wrapper safely quoting spaces/apostrophes in both binary and pointer paths
- [ ] `prepend_path_entry` prepends `bin_dir` ahead of existing `PATH` and inserts `PATH` when absent
- [ ] Executing `bin/tddy-tools submit` from an unrelated directory (`/tmp/...`) with zero `TDDY_*` env reaches the session named by `<session_dir>/session.json`
- [ ] `TurnFiles::write_session_pointer` writes `<session_dir>/session.json` without creating `<workdir>/.tddy/session.json` or mutating `.git/info/exclude`
- [ ] `resolve_session` / `resolve_session_with_file` ignores any `.tddy/session.json` in `cwd` or an ancestor directory (returns `Nowhere`)

## Acceptance Tests

### tddy-tools-cli
- [ ] **Integration**: `per_session_wrapper_on_path_reaches_the_session_from_any_cwd_with_no_tddy_env` (`packages/tddy-tools-cli/tests/home_session_pointer.rs`)
- [ ] **Integration**: `tddy_tools_ignores_a_session_pointer_planted_in_the_working_directory_or_parent_repo` (`packages/tddy-tools-cli/tests/home_session_pointer.rs`)

### tddy-agent-backend
- [ ] **Unit**: `write_session_tools_wrapper_creates_an_executable_quoted_wrapper_and_prepends_path` (`packages/tddy-agent-backend/tests/session_pointer.rs`)
- [ ] **Unit**: `turn_files_writes_session_pointer_into_the_session_dir_and_leaves_the_repo_untouched` (`packages/tddy-agent-backend/tests/session_pointer.rs`)

### tddy-tools
- [ ] **Unit**: `resolve_session_with_file_never_walks_upward_for_a_dot_tddy_session_json` (`packages/tddy-tools/tests/session_source_unit.rs`)

## Technical Debt & Production Readiness

*(Populated during development.)*

## Decisions & Trade-offs

- **Kept as one atomic node (Complexity 5) per operator confirmation**: Moving writers and removing the upward walk in one PR avoids any window where half the writers use `<tddy_home>` and half still write `<repo>/.tddy/session.json`.
- **Per-session `bin/tddy-tools` wrapper on `PATH` (Option B) over `TDDY_SESSION_POINTER` env var**: Preserves the `#agent-tools 28/28` zero-`TDDY_*` agent environment invariant (`agent_env_allow_list`, `exec_shell_no_tddy_env`) and matches `#host-launch` 4/5's `PATH`-wrapper pattern. Trade-off: invoking `tddy-tools` by absolute path skips the wrapper (all prompts/guidance invoke bare `tddy-tools`, and MCP registrations pass env / `--session-file` directly).

## Refactoring Needed

### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)

## Validation Results

*(Populated during validation.)*

## References

- [PRD-2026-12-15-home-session-pointer.md](../../ft/daemon/1-WIP/PRD-2026-12-15-home-session-pointer.md)
- [2026-11-07-session-pointer-ownership.md](../changesets/2026-11-07-session-pointer-ownership.md)
- [2026-12-13-host-launch-tools-shim.md](../changesets/2026-12-13-host-launch-tools-shim.md)

## TODO

- [x] Record initial discovery (`2026-12-15-home-session-pointer-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (auto-approved by operator)
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-agent-backend -p tddy-tools -p tddy-tools-cli -p tddy-agent-launch -p tddy-session-split -p tddy-session-lifecycle`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-agent-backend -p tddy-tools -p tddy-tools-cli -p tddy-agent-launch -p tddy-session-split -p tddy-session-lifecycle -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
